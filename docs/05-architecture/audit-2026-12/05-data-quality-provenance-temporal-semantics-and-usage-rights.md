# 5. Data quality, provenance, temporal meaning, and usage rights

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q044 to … (Q044, Q045, Q046, Q047, Q048, Q049, Q050, Q051, Q052, Q053, Q054, Q055, Q056, Q057, Q058, Q059, Q247, Q249, Q250): 19 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category covers what the product tells a caller about the quality of the data it returns, where that data came from, which dates apply to it, whether it can be reproduced or placed in history, and what the publishers allow anyone to do with it. The product is a live reader: it fetches from a government portal when a tool is called and keeps only short-lived caches (`docs/05-architecture/state-and-cache-policy.md:14-20`). That design shapes every answer below, because there is no stored copy against which quality, history or lineage could be measured.

Question ranges answered here:

- Data quality: [Q044](#q044) to [Q048](#q048) (quality dimensions, handling of defects, quality at each level, missing-value meaning, validation failure behaviour).
- Provenance and lineage: [Q049](#q049) to [Q052](#q052) (source and time of each result, transformation lineage, derived indicators, confidence and caveats).
- Temporal meaning: [Q053](#q053) to [Q056](#q056) (date vocabulary, history, as-known-at queries, freshness).
- Usage rights: [Q057](#q057) to [Q059](#q059), and the legal and language items [Q247](#q247), [Q249](#q249) and [Q250](#q250).

What this category leaves to its neighbours:

- Privacy and personal data belong to category 11.
- The canonical meaning of entities, codes and units belongs to category 4. Here only the quality and date signals attached to values are considered.
- The shape of the result envelope (field names, versioning, error vocabulary) belongs to category 7. This category proposes what the envelope should carry about quality, dates and terms; category 7 owns how the envelope changes.
- Hosting, deployment and infrastructure are out of scope for the whole audit.

## Current-state architecture

All of the following is observed fact at the audit commit.

**One response contract carries every quality signal.** Structured results are wrapped in an envelope with `data`, `source`, `caveats` and `warnings` (`crates/tn-mcp-common/src/envelope.rs:23-78`). The `source` block (`Provenance`, `crates/tn-mcp-common/src/envelope.rs:264-277`) holds the portal name, an optional URL with query string removed, and `retrieved_at`. The caveat vocabulary has six tags: stale, truncated, uncertain header, partial coverage, plaintext transport and portal-sourced text. A conformance test checks that no server builds its own provenance (`tests/conformance/tests/provenance.rs::no_server_builds_its_own_provenance`). Adding a caveat tag is a documented minor version change (`docs/01-program/COMPATIBILITY.md:180-195`).

**Dates.** `retrieved_at` is the call-time fetch date. When a cache entry is served after a failed refresh, the date is back-dated and a stale caveat is added (`crates/tn-mcp-common/src/envelope.rs:385-406`; test `crates/tn-mcp-common/src/envelope.rs::a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer`). A cache hit inside its freshness window carries no age, so it is stamped as retrieved now (`crates/tn-cache/src/entry.rs:40-56`; see [CR-016](code-review.md#cr-016)). CKAN `last_modified` is the portal's metadata edit date, which the client's own comment says is not a freshness signal (`crates/tn-ckan-client/src/models.rs:123-132`); the data period fields are returned only by dataset detail (`crates/tn-ckan-server/src/server.rs:930-940`). No field is named publication date, effective date or reporting period.

**Quality signals exist per tool.** Tables report truncation, dropped columns and header confidence (`crates/tn-tabular/src/mcp.rs:111-150`). Climate readings that are not finite numbers are rejected and counted (`crates/tn-ckan-server/src/climate.rs:339-358`). Interior division sources that disagree are listed rather than merged (`crates/tn-html-crawl/src/divisions.rs:214-219`). INS values that do not parse keep their raw text, and an INS value cannot be returned without its indicator attribution (`crates/tn-ins-client/src/observations.rs:1155-1168`; `crates/tn-ins-client/src/elements.rs:65-77`).

**Usage rights.** The only licence statement is the README sentence that data is "most commonly" under an open licence (`README.md:1337-1343`). The licence string is returned by `get_dataset_metadata` only (`crates/tn-ckan-server/src/server.rs:930-940`). The host allowlist is a security control, not a rights control (`crates/tn-http/src/allowlist.rs:65-89`). The Environment ministry page that links the workbooks states all rights reserved (`fixtures/html/environnement_open_data.html:1241`).

**What does not exist.** Verified by code searches recorded in the answers: no quality score or profile ([Q044](#q044)), no lineage or transformation list ([Q050](#q050)), no revision, `as_of` or validity fields ([Q054](#q054), [Q055](#q055)), no licence register or per-result terms, and no code that checks source terms when combining sources ([Q058](#q058)).

## Assessment

**Status picture.** Of the 19 questions in this category, one is decided ([Q052](#q052), the caveat mechanism) and 18 are undecided. None is fully implemented: 11 are partially implemented, 7 are not implemented, and one ([Q051](#q051), derived indicators) is not applicable because the product computes none. Two are verified by tests ([Q049](#q049), [Q052](#q052)), 16 by reading code, and one ([Q247](#q247)) rests on documents only.

**Strengths.** Result-level source and time are present on every structured result and enforced by construction ([Q049](#q049)). INS attribution is mandatory ([Q052](#q052)). Raw text is preserved next to parsed values ([Q045](#q045), [Q047](#q047)).

**Material gaps and risks.**

- Quality is reported only where an author happened to attach a flag. The same defect is rejected, counted or silently dropped depending on the tool ([Q044](#q044), [Q046](#q046), [Q048](#q048)). Confirmed tabular defects alter data without a caveat: decimal-comma CSVs ([CR-009](code-review.md#cr-009)), non-UTF-8 text ([CR-049](code-review.md#cr-049)), cell cut-off ([CR-048](code-review.md#cr-048)), hidden sheets ([CR-046](code-review.md#cr-046)) and unreadable sheets ([CR-148](code-review.md#cr-148)) ([Q045](#q045)).
- Freshness is overstated for fresh cache hits by up to the cache window ([CR-016](code-review.md#cr-016), [TD-004](tech-debt-register.md#td-004)) ([Q049](#q049), [Q056](#q056)). Dates are strings in three formats and CKAN dates carry no time zone ([Q053](#q053)).
- Missing, suppressed and not-applicable values share no vocabulary ([Q047](#q047)). Number and date parsing is re-implemented in several crates ([TD-010](tech-debt-register.md#td-010)).
- Rights are the largest exposure. No per-source terms register exists ([TD-002](tech-debt-register.md#td-002)), the README sentence is unsupported by fixtures ([CR-071](code-review.md#cr-071)), and results from most tools carry no terms ([Q057](#q057), [Q059](#q059), [Q249](#q249)). The answer record judges the absence to be of little consequence while the product is free and read-only, and a risk before any paid or redistributed offering ([Q058](#q058)); whether that exposure is acceptable is for Legal Counsel and the Commercial Owner to decide, not this audit. Legal readings are not made here; they need qualified legal review ([Q247](#q247)).
- Whether models weigh caveats correctly was never measured ([Q052](#q052)).

## Target direction (proposed)

Everything in this section is proposed and awaits the owners named in the next section.

1. **A small, explicit quality contract, not a score.** Proposed: the Product Owner chooses a short list of signals the envelope will carry (timeliness, completeness of the returned window, parse validity, cross-source consistency), and states that accuracy and referential integrity are not measured because nothing is stored. Alternative: keep caveats only and document the absence; this is cheaper but leaves model trust uncalibrated. Addresses [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116). A numeric confidence score is not proposed.
2. **No silent alteration.** Proposed: fix the tabular defects first, then adopt one rule that any row or value dropped, coerced or repaired is counted and reported. Alternative: reject on any row defect, which is simpler but lets one bad row block a portal the product does not control. Addresses [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194), [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158), [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158).
3. **Truthful and richer dates.** Proposed: report cache age on fresh hits, add source-stated update time and request identifiers to provenance, and add a compact period and cadence to row results with an explicit "not stated" marker. Addresses [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165), [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165). The vocabulary itself is a Data Steward decision: [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117).
4. **Say plainly what is not tracked.** Proposed: document the product as a current-view reader, with no revisions, as-known-at queries or lineage, until an owner decides otherwise ([#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#185](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/185), [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111)). Alternative: a snapshot store, which changes the stateless design and raises retention and licence questions.
5. **A reviewed terms register that code reads.** Proposed: Legal Counsel reviews each source ([#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118)); the Data Steward records terms in a register ([#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168)) and asks publishers with missing or placeholder terms ([#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169)); every data-bearing result then carries licence, producer and last-update date ([#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178)), propagated through joins and caches ([#179](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/179)), with language rules decided first ([#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118)). Sequence the code after counsel's answers, so wrong rules are not encoded. The README wording is corrected meanwhile ([#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182)). Trade-off: the register needs upkeep when portals change terms.

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by |
|---|---|---|---|
| Which quality signals and levels the envelope commits to | Product Owner | [Q044](#q044), [Q046](#q046), [Q052](#q052) | [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) |
| Policy for rows dropped, coerced or repaired, and for duplicates, outliers and conflicts | Technical Lead, with the Data Steward | [Q045](#q045), [Q048](#q048) | [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158), [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158) |
| Meaning of missing, suppressed, not-applicable and unknown values | Data Steward | [Q047](#q047) | [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) |
| Whether results declare applied transformations | Technical Lead | [Q050](#q050) | [#185](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/185) |
| Whether derived indicators are in scope, and how methodologies would be versioned | Product Owner | [Q051](#q051) | [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) |
| Date vocabulary separating source dates, periods and retrieval time | Data Steward | [Q053](#q053), [Q056](#q056) | [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) |
| Whether history, revisions and as-known-at queries are required, or the product is documented as current-view only | Product Owner | [Q054](#q054), [Q055](#q055) | [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137), [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) |
| Legal review of reuse, redistribution and commercial terms per source | Legal Counsel | [Q057](#q057), [Q058](#q058), [Q059](#q059), [Q247](#q247) | [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) |
| Rule for combining sources and for any paid capability | Commercial Owner | [Q058](#q058) | [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119) |
| Languages and rendering rules for attribution and licence notices | Legal Counsel | [Q250](#q250) | [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) |
| Contents and ownership of the per-source reuse-terms register | Data Steward | [Q057](#q057), [Q249](#q249) | [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168), [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) |

[Q052](#q052) is recorded as decided for the caveat mechanism itself; it appears in the first row only because which quality signals that mechanism carries is still open ([#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116)). [Q049](#q049) (owner: Technical Lead) is undecided for record-level provenance but has no decision gap of its own: its open items are engineering work tracked by [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165) and [#166](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/166).

## Validation plan

**Tests that exist today.**

- `crates/tn-mcp-common/src/envelope.rs::a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` (stale dating).
- `tests/conformance/tests/provenance.rs::no_server_builds_its_own_provenance` (provenance built in one place).
- `crates/tn-ins-client/src/server.rs::no_tool_can_emit_an_observation_without_attribution` and `crates/tn-ins-client/src/observations.rs::an_indicator_with_no_attribution_fails_the_whole_batch` (mandatory attribution).
- `crates/tn-ckan-server/src/server.rs::a_harvested_copy_says_where_its_original_is` and `crates/tn-ckan-server/src/server.rs::every_record_is_cited_by_a_url_that_names_it` (source citation).
- `crates/tn-tabular/src/table.rs::a_truncated_or_uncertain_table_demands_a_caveat` and `crates/tn-tabular/src/table.rs::blank_text_counts_as_null` (table caveats, blanks).
- `crates/tn-ckan-server/src/climate.rs::a_value_that_is_not_a_number_is_rejected_rather_than_coerced` and `crates/tn-html-crawl/src/divisions.rs::two_rows_that_key_alike_are_refused_rather_than_merged` (rejection and refusal to merge).

**Tests and measurements that do not exist yet (proposed).**

- An end-to-end test that a fresh cache hit reports its true age ([TD-004](tech-debt-register.md#td-004)).
- Fixtures and regression tests for each tabular defect listed in the assessment, using layouts Tunisian workbooks actually use ([TD-021](tech-debt-register.md#td-021)).
- Golden tests that a licence or terms reference is present in every data-bearing tool result, and survives a join and a cache hit.
- Golden tests for French and Arabic notices once the language decision is made.
- An evaluation of whether models act on caveats (an open item the answers link to the prior audit's TOOL-27).

**Reviews and sign-offs.** Product Owner approval of the quality and date contracts; Data Steward approval of the date vocabulary, value states and register; Legal Counsel review of every source's terms and of the governing-instruments table; Commercial Owner approval before any paid capability. Any new caveat tag follows the compatibility rule in `docs/01-program/COMPATIBILITY.md:180-195`.

## Cross-references

- [Q246](04-canonical-data-model-and-semantic-interoperability.md#q246) (category 4): Tunisian conventions for dates, time zones and number formats; this category only decides which date concepts are exposed ([Q053](#q053)).
- [Q251](04-canonical-data-model-and-semantic-interoperability.md#q251) (category 4): localised fixtures and semantic-quality checks for Arabic and French values; this category owns the notice wording question ([Q250](#q250)).
- [Q063](06-data-representation-query-model-and-analytical-execution.md#q063) (category 6): which transformations happen at ingestion or at query time; relevant because this product has no ingestion layer.
- [Q148](11-security-architecture.md#q148) and [Q248](11-security-architecture.md#q248) (category 11): personal data and data-protection duties in public datasets; privacy is not decided here.
- Result envelope versioning and the error vocabulary (category 7) own how the proposed fields would be added.
- [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) is the open capability-expansion epic that would own any future aggregation or cross-source tools, which is what would make lineage necessary ([Q050](#q050)).
- [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) item 27 records the owner decision that the product's own figures carry measurement dates; it does not cover source dates.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 19 | 1 | 18 | 0 | 0 |
| 5.1 Data quality and validation | 5 | 0 | 5 | 0 | 0 |
| 5.2 Provenance and lineage | 4 | 1 | 3 | 0 | 0 |
| 5.3 Temporal semantics and historical data | 4 | 0 | 4 | 0 | 0 |
| 5.4 Licensing and permissible use | 3 | 0 | 3 | 0 | 0 |
| Tunisia-specific supplement | 3 | 0 | 3 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 19 | 0 | 11 | 7 | 1 |
| 5.1 Data quality and validation | 5 | 0 | 5 | 0 | 0 |
| 5.2 Provenance and lineage | 4 | 0 | 2 | 1 | 1 |
| 5.3 Temporal semantics and historical data | 4 | 0 | 2 | 2 | 0 |
| 5.4 Licensing and permissible use | 3 | 0 | 1 | 2 | 0 |
| Tunisia-specific supplement | 3 | 0 | 1 | 2 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 19 | 2 | 16 | 1 | 0 | 0 | 0 |
| 5.1 Data quality and validation | 5 | 0 | 5 | 0 | 0 | 0 | 0 |
| 5.2 Provenance and lineage | 4 | 2 | 2 | 0 | 0 | 0 | 0 |
| 5.3 Temporal semantics and historical data | 4 | 0 | 4 | 0 | 0 | 0 | 0 |
| 5.4 Licensing and permissible use | 3 | 0 | 3 | 0 | 0 | 0 | 0 |
| Tunisia-specific supplement | 3 | 0 | 2 | 1 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 19 | 0 | 2 | 17 | 0 |
| 5.1 Data quality and validation | 5 | 0 | 0 | 5 | 0 |
| 5.2 Provenance and lineage | 4 | 0 | 0 | 4 | 0 |
| 5.3 Temporal semantics and historical data | 4 | 0 | 0 | 4 | 0 |
| 5.4 Licensing and permissible use | 3 | 0 | 1 | 2 | 0 |
| Tunisia-specific supplement | 3 | 0 | 1 | 2 | 0 |

## Answer records

## 5.1 Data quality and validation

<a id="q044"></a>

### Q044 — Which quality dimensions will be measured, including completeness, validity, consistency, uniqueness, timeliness, accuracy, and referential integrity?

| Field | Value |
|---|---|
| Subcategory | 5.1 Data quality and validation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No repository document or issue names the quality dimensions to measure, so the decision is UNDECIDED. Only timeliness (stale caveat) and a narrow part of completeness/validity (truncation, header confidence, non-finite rejection) exist, so implementation is PARTIAL; verified by reading code. Choosing dimensions is an owner decision.

**Current state (fact).**

The system does not compute a quality score or profile. A grep for quality scores, completeness or confidence scores finds nothing (see absence item). What exists is a set of narrow signals that touch four of the seven dimensions. **Timeliness**: `retrieved_at` on every envelope, a `stale` caveat when a cache entry is served after a failed refresh with `retrieved_at` back-dated (`crates/tn-mcp-common/src/envelope.rs:389-406`; test `a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` passed). A cache hit still inside its freshness window is stamped as retrieved now with no caveat (`crates/tn-cache/src/entry.rs:40-56`). Dataset detail passes through the portal's `temporal_startDate`, `temporal_endDate` and `temporal_frequency` where present (`crates/tn-ckan-server/src/server.rs:930-940`), but the models note `metadata_modified` is not a freshness signal (`crates/tn-ckan-client/src/models.rs:123-132`). **Completeness**: a `truncated` caveat and a `partial_coverage` caveat for dropped columns (`crates/tn-tabular/src/mcp.rs:111-150`). **Validity**: header confidence High/Low/None (`crates/tn-tabular/src/parse.rs:874-925`), non-finite numbers rejected in climate readings (`crates/tn-ckan-server/src/climate.rs:339-358`). **Consistency**: the Interior division join reports disagreements between its four source datasets instead of resolving them (`crates/tn-html-crawl/src/divisions.rs:35-36`, `:214-219`; test `the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` passed). **Uniqueness, accuracy, referential integrity**: no code measures them; harvested-copy detection is a caveat on search results, not a uniqueness measure.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:23-78` — The complete caveat vocabulary: six variants, the only quality-like signals in the response contract.
- code — `crates/tn-tabular/src/mcp.rs:111-150` — Truncated, dropped-column and header-confidence caveats are the completeness and validity signals for tables.
- code — `crates/tn-tabular/src/parse.rs:874-925` — Header confidence heuristic: the only structural-validity score, three levels.
- code — `crates/tn-cache/src/entry.rs:40-56` — Fresh carries no age, so only stale hits can report age (timeliness gap).
- code — `crates/tn-html-crawl/src/divisions.rs:189-219` — Cross-source consistency is surfaced as an explicit list of disagreements.
- test — `crates/tn-mcp-common/src/envelope.rs::a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` — Passed in test_all.log; shows the stale timeliness signal.
- test — `crates/tn-tabular/src/table.rs::a_truncated_or_uncertain_table_demands_a_caveat` — Passed; shows a truncated or low-confidence table needs a caveat.
- absence — `grep -rniE "quality_score|data_quality|confidence_score|completeness" --include=*.rs crates servers` — No output: no quality score or completeness measure exists in code.
- doc — `docs/01-program/ARCHITECTURE.md:34` — States the six-variant caveat vocabulary as an invariant; it is the only documented quality surface.

**Assessment.**

The product measures nothing at dataset or field level; quality is conveyed as ad hoc caveats raised only when a code path happens to detect a condition. Of the seven dimensions asked about, timeliness and completeness are partially signalled, validity partially, consistency in one tool, and uniqueness, accuracy and referential integrity not at all. Timeliness is also misreported on fresh cache hits (confirmed review finding [CR-016](code-review.md#cr-016)). Inference: because the server is a pass-through with no stored copy of portal data, measuring accuracy or referential integrity would need either per-call profiling or a new subsystem, so the owner's scope decision (what the product promises) should come before engineering.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: Decide an explicit, small set of quality dimensions the product will report per call (suggested starting set: timeliness, completeness-of-window, validity-of-parse, consistency-where-multiple-sources), expressed as new minor-version caveats or one optional `quality` object, and state explicitly that accuracy and referential integrity are not measured because the system holds no reference copy. Alternative: keep caveats only and document that no quality measures exist; trade-off is lower model trust calibration. Dependencies: COMPATIBILITY.md minor-bump rule for caveats.

**Validation.** Decision record approved; golden tool-schema files updated; conformance test asserting each chosen signal is present for each tool family.

**Related questions.** [Q045](#q045), [Q046](#q046), [Q047](#q047), [Q048](#q048), [Q052](#q052), [Q053](#q053), [Q054](#q054)

**GitHub work.**

- [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured — Decision P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q045"></a>

### Q045 — How will missing values, malformed values, duplicates, inconsistent formats, conflicting records, invalid relationships, and suspicious outliers be detected and handled?

| Field | Value |
|---|---|
| Subcategory | 5.1 Data quality and validation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No policy document defines detection and handling rules, so UNDECIDED. Detection exists for some defect kinds in some tools (unparseable climate values, out-of-box coordinates, non-numeric INS values, duplicated governorate keys in the division join) and is absent for outliers, general duplicates and conflicting records outside the division join, so PARTIAL; traced in code and confirmed by passed tests. The specific silent-alteration defects are fixable from code, but which defect classes to detect and how to handle each (reject, flag, pass through) is a handling policy an owner must set, so HUMAN_DECISION_REQUIRED.

**Current state (fact).**

Handling is per tool and per defect, not a shared validation layer. **Missing values**: spreadsheet blanks become `Cell::Null` and JSON null (`crates/tn-tabular/src/table.rs:55`, `crates/tn-tabular/src/mcp.rs:168`); INS values that do not parse keep `raw_value` and a null number (`crates/tn-ins-client/src/observations.rs:1131-1224`; tests `a_non_numeric_value_is_reported_rather_than_dropped`, `a_value_that_does_not_parse_keeps_what_the_portal_sent` passed); a climate row with no unit gets the text `unknown`. **Malformed values**: climate readings that are not finite numbers (`N/A`, empty, `null`, `-`) are rejected and counted in `unparseable_values` (`crates/tn-ckan-server/src/climate.rs:339-358`, `:778-790`; test `a_value_that_is_not_a_number_is_rejected_rather_than_coerced` passed); place rows with coordinates outside a Tunisia box are skipped with a debug log only (`crates/tn-ckan-server/src/places.rs:320-378`). **Duplicates**: link de-duplication in the crawl harvester (`crates/tn-html-crawl/src/harvest.rs:143`), harvested-copy labelling on search results, and one record-level check: the Interior division join refuses (fails the call with a shape-changed error) when two governorate rows key to the same name instead of merging them (`crates/tn-html-crawl/src/divisions.rs:369-376`; test `two_rows_that_key_alike_are_refused_rather_than_merged` passed). No general duplicate-record detection exists for tables, DataStore rows or INS series. **Inconsistent formats**: dates and units are passed through as strings; numbers in XLSX integer cells serialise as floats (`crates/tn-tabular/src/parse.rs:565-571`). **Conflicting records**: the Interior division join lists disagreements between sources (`crates/tn-html-crawl/src/divisions.rs:35-36`). **Invalid relationships and outliers**: a grep finds no outlier or anomaly detection; no referential checks exist beyond joining by governorate name. Confirmed review findings show silent alteration in tabular parsing: merged cells yield null labels ([CR-008](code-review.md#cr-008), no `merge` handling in `crates/tn-tabular/src`), semicolon CSVs with decimal commas are garbled with header confidence High ([CR-009](code-review.md#cr-009)), non-UTF-8 CSV is decoded as Windows-1252 without a signal (`crates/tn-tabular/src/parse.rs:713-775`), cells are cut at the cell cap without a flag (`crates/tn-tabular/src/parse.rs:648-657`), hidden and failing sheets are not distinguished.

**Evidence.**

- code — `crates/tn-ckan-server/src/climate.rs:339-358` — Rejects non-finite or unparseable values; missing unit becomes unknown.
- code — `crates/tn-ckan-server/src/climate.rs:778-790` — Unparseable rows are counted and reported, not silently skipped.
- code — `crates/tn-ckan-server/src/places.rs:320-378` — Out-of-Tunisia coordinates dropped; only a debug log records it.
- code — `crates/tn-ins-client/src/observations.rs:1131-1224` — INS: unparseable value keeps raw text; missing attribution fails the call.
- code — `crates/tn-tabular/src/parse.rs:713-775` — Encoding fallback to Windows-1252 with no caveat to the caller.
- code — `crates/tn-tabular/src/parse.rs:648-657` — Cells silently cut at the byte cap.
- code — `crates/tn-html-crawl/src/divisions.rs:369-376` — Division join: a governorate name that keys to one already taken fails the call rather than merging two rows (the only record-level duplicate check).
- test — `crates/tn-html-crawl/src/divisions.rs::two_rows_that_key_alike_are_refused_rather_than_merged` — Passed in test_all.log; duplicated governorate rows are refused, not merged.
- test — `crates/tn-ckan-server/src/climate.rs::a_value_that_is_not_a_number_is_rejected_rather_than_coerced` — Passed; sentinels are rejected, not coerced to zero.
- test — `crates/tn-ins-client/src/observations.rs::a_non_numeric_value_is_reported_rather_than_dropped` — Passed; n/a is kept as raw_value with a null number.
- absence — `grep -rniE "outlier|z-score|zscore|anomaly detect" --include=*.rs crates servers` — One unrelated comment in error.rs:398; no outlier detection.
- absence — `grep -rniE "merge" crates/tn-tabular/src | wc -l` — Result 0: merged spreadsheet cells are not handled.

**Assessment.**

Where detection exists it is conscientious (counted rejections, raw text preserved), but coverage is uneven and several paths alter data without telling the caller, which is the riskiest class for a model that cites results. Duplicates and outliers are not handled at all; this is partly defensible because the server does not own the data, but then the product should say so. The confirmed tabular findings (merged cells, encoding, decimal commas, cell cut-off) are defects, not design choices.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) Fix the silent-alteration defects in tn-tabular first (bug gap). (2) Adopt a rule that any row or value dropped, coerced or repaired is counted and reported in a caveat. (3) Decide with the Data Steward whether duplicates, outliers and conflicts are detected (pass-through with explicit non-detection statement is a valid alternative given the no-store design). Trade-off: more caveats lengthen responses.

**Validation.** Fixture tests per defect class; conformance test that no tool drops rows without a count; review of tool descriptions stating what is not detected.

**Related questions.** [Q044](#q044), [Q047](#q047), [Q048](#q048), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060), [Q061](06-data-representation-query-model-and-analytical-execution.md#q061), [Q062](06-data-representation-query-model-and-analytical-execution.md#q062)

**GitHub work.**

- [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194) Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158) Rows dropped by validation are counted and explained in the tool result, not only in logs — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#195](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/195) CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#268](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/268) TabularTable::needs_caveat covers dropped columns and the tn-tabular docs describe the PDF reader — Engineering P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#270](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/270) XLS, XLSX and CSV readers apply the same column, row and text caps — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#284](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/284) Place and taxi tools stop silently dropping resources or ignoring location arguments — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#285](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/285) Tabular row tools resolve column names and formats correctly: control characters, count columns — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#292](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/292) Interior delegation tables keep their governorate column when the portal uses row-spanned cells — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#295](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/295) Division join refuses an extra row such as a totals line instead of adding a 25th governorate — Investigation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q046"></a>

### Q046 — Will quality be measured at source, dataset, field, record, and derived-result levels, and how will those measures be made available to consumers?

| Field | Value |
|---|---|
| Subcategory | 5.1 Data quality and validation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document decides measurement levels, so UNDECIDED. Signals exist at result and (for tables) file level only, so PARTIAL, verified by code reading. Which levels to commit to is an owner decision.

**Current state (fact).**

Quality information is available at the **result level** (the envelope's `caveats` and `warnings`, `crates/tn-mcp-common/src/envelope.rs:264-440`) and, for tables, at **dataset/file level** (header confidence, truncated and dropped-column flags on `TabularTable`, `crates/tn-tabular/src/table.rs:127-160`, rendered by `crates/tn-tabular/src/mcp.rs:111-150`). **Source level**: `list_portals` reports per-portal health and reasons with a `partial_coverage` caveat when a portal is unavailable (`crates/tn-ckan-server/src/server.rs:650-742`). **Field level**: CKAN `get_resource_schema` returns the portal's declared field types and the row tool warns when every column is typed `text` upstream (`crates/tn-ckan-server/src/rows.rs:264-272`); inferred column types exist for spreadsheets (`crates/tn-tabular/src/table.rs:213-260`). **Record level**: none; no record carries a quality flag. **Derived-result level**: the climate reading result carries `unparseable_values` and `matched` counts (`crates/tn-ckan-server/src/climate.rs:246-258`); INS series carry attribution but no quality field. Consumers get these only inside the tool result; the product exposes no MCP resources, prompts or separate quality tool (only `tools` is declared, `crates/tn-mcp-common/src/identity.rs:96`). Metrics are in-process operational counters, not data quality (`crates/tn-observability/src/metrics.rs:31-137`).

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:264-440` — Envelope: provenance, caveats and warnings are the only channel to the consumer.
- code — `crates/tn-tabular/src/table.rs:127-160` — File-level flags: truncated, dropped_columns, header_confidence.
- code — `crates/tn-ckan-server/src/server.rs:650-742` — Source-level health with reasons and partial_coverage caveat.
- code — `crates/tn-ckan-server/src/rows.rs:264-272` — Field-level warning that all columns are typed text upstream.
- code — `crates/tn-ckan-server/src/climate.rs:246-258` — Derived-result counts: matched and unparseable_values.
- code — `crates/tn-mcp-common/src/identity.rs:96` — Only the tools capability is declared; no resources or prompts for quality reports.
- absence — `grep -rnE 'enable_resources|enable_prompts|enable_logging|enable_completions|enable_tasks' --include=*.rs crates servers tests` — 0 matches: no MCP resources or prompts channel for quality metadata.

**Assessment.**

Levels are present only where a tool author happened to attach a flag; there is no record-level or field-profile measure and no consistent place a consumer can read them from. Because the system stores no data, per-field measures would be computed on demand from the window returned, which would describe the window, not the dataset: a limitation to state, not hide (inference).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: Define which levels are committed. Suggested: source (portal health, already present), dataset/file (parse flags), result (counts of dropped, coerced, unparseable), field (declared vs inferred type, null count in the returned window), and no record-level flags in v1. Expose them in the envelope, not a separate resource, to keep clients simple. Alternative: a dedicated profiling tool. Depends on Q044 decision.

**Validation.** Schema goldens updated; conformance test that every tool family exposes the committed level fields; manual review against one example per family.

**Related questions.** [Q044](#q044), [Q047](#q047), [Q052](#q052), [Q049](#q049)

**GitHub work.**

- [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured — Decision P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q047"></a>

### Q047 — How will the system distinguish unavailable data, unknown values, not-applicable values, suppressed values, and values that are genuinely empty?

| Field | Value |
|---|---|
| Subcategory | 5.1 Data quality and validation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document defines the value-state vocabulary, so UNDECIDED. Some paths keep raw text or label unknown values and the models note that an absent licence means none recorded, but no cross-source distinction exists, so PARTIAL; code-verified. The vocabulary needs a data steward.

**Current state (fact).**

There is no shared representation for unavailable, unknown, not-applicable, suppressed or empty. Observed per-source handling: spreadsheet blank cells become `Cell::Null` and serialise as JSON null, and blank text counts as null (`crates/tn-tabular/src/table.rs:50-56`; test `blank_text_counts_as_null` passed), so a missing cell and an empty string are the same. INS parses a value to `Option<f64>` and, when it does not parse, keeps the raw text; an empty `<Set/>` gives null with raw `""` and text `n/a` gives null with raw `n/a` (`crates/tn-ins-client/src/observations.rs:109-161`, tests at `:905-925` including `a_non_numeric_value_is_reported_rather_than_dropped`). The climate path rejects `N/A`, empty, `null` and `-` and counts them, and uses the literal `unknown` for a missing unit (`crates/tn-ckan-server/src/climate.rs:339-358`, `:1132-1141`). CKAN metadata fields are `Option` and the models state an absent licence "means the portal recorded none" (`crates/tn-ckan-client/src/models.rs:133-139`). DataStore rows are passed as the portal sent them. No code recognises suppression markers (see absence item). The INS `measurable` flag and `Source: not stated by the portal` wording are indicator concepts applied to region hits (review [CR-122](code-review.md#cr-122)).

**Evidence.**

- code — `crates/tn-tabular/src/table.rs:50-56` — Null and blank text are both is_null: missing and empty are merged.
- code — `crates/tn-ins-client/src/observations.rs:109-161` — INS value is Option<f64> plus raw_value; unparseable keeps the portal text.
- code — `crates/tn-ckan-server/src/climate.rs:339-358` — Sentinels rejected; missing unit labelled unknown.
- code — `crates/tn-ckan-client/src/models.rs:133-139` — Absent licence is documented as no record, not unlicensed.
- test — `crates/tn-tabular/src/table.rs::blank_text_counts_as_null` — Passed; blank text and null are treated alike.
- test — `crates/tn-ins-client/src/observations.rs::a_non_numeric_value_is_reported_rather_than_dropped` — Passed; n/a kept as raw_value with value null.
- test — `crates/tn-ckan-server/src/climate.rs::a_missing_unit_is_labelled_rather_than_left_blank` — Passed; unknown unit labelled.
- absence — `grep -rniE "suppress|not applicable|not_applicable|\bn/a\b" --include=*.rs crates servers` — Only test strings and a comment (observations.rs:917, climate.rs:1135-1137); no suppression or not-applicable handling in code paths.

**Assessment.**

A consumer cannot tell a null that means 'portal published nothing' from one that means 'cell was blank in the workbook' or 'portal said n/a'. For statistics this matters (a suppressed value read as zero or missing at random misleads). Whether the sources even use such markers consistently is not established (live portals unreachable from the audit environment).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: The Data Steward defines a minimal value-state vocabulary (for example value, empty, unknown, not_applicable, suppressed, unavailable) and a per-source mapping table, starting with INS where the portal's own markers can be read from recorded fixtures, and keeps the raw text alongside as INS already does. Alternative: document that nulls are pass-through and never imply meaning. Trade-off: richer states add schema surface and client complexity.

**Validation.** Mapping table reviewed by steward; fixture per state per source; golden schema diff.

**Related questions.** [Q045](#q045), [Q044](#q044), [Q048](#q048), [Q063](06-data-representation-query-model-and-analytical-execution.md#q063)

**GitHub work.**

- [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources — Decision P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q048"></a>

### Q048 — What happens when validation fails: reject the data, quarantine it, accept it with warnings, apply a documented correction, or expose multiple source values?

| Field | Value |
|---|---|
| Subcategory | 5.1 Data quality and validation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No policy chooses between reject, quarantine, warn, correct or expose-both, so UNDECIDED. Rejection, warnings and exposure of conflicts each exist in some tool; quarantine and documented correction do not, so PARTIAL, code-verified. The policy is an owner decision.

**Current state (fact).**

Behaviour on validation failure is chosen per tool: **Reject the whole call**: an INS observation without attribution fails the batch (`crates/tn-ins-client/src/observations.rs:1155-1168`; tests `an_indicator_with_no_attribution_fails_the_whole_batch`, `an_empty_attribution_line_is_refused` passed), a changed page shape in an answering division source fails the whole `get_administrative_divisions` call (`crates/tn-html-crawl/src/divisions.rs:289-298`), and so do two governorate rows that key alike (`crates/tn-html-crawl/src/divisions.rs:369-376`; test `two_rows_that_key_alike_are_refused_rather_than_merged` passed). **Skip and count**: climate unparseable values (`crates/tn-ckan-server/src/climate.rs:778-790`). **Skip silently**: out-of-Tunisia coordinates (debug log only, `crates/tn-ckan-server/src/places.rs:320-378`); a spreadsheet sheet that fails to open is skipped and the next presented as the first with rows (review [CR-148](code-review.md#cr-148)). **Accept with warnings**: `uncertain_header`, `truncated`, `partial_coverage` caveats. **Documented correction**: the CP850 repair in the folding function is for comparison only and never displayed (`crates/tn-mcp-common/src/text.rs:138-176`); no correction is applied to returned data except sanitising hidden characters, with `portal_sourced_text`/`partial_coverage` noted (`docs/01-program/SECURITY-MODEL.md:66-70`). **Expose multiple values**: only the Interior division disagreements (`crates/tn-html-crawl/src/divisions.rs:214-219`). **Quarantine**: no store exists, so none (the system keeps no records; `docs/01-program/ARCHITECTURE.md:60-70` lists state held).

**Evidence.**

- code — `crates/tn-ins-client/src/observations.rs:1155-1168` — Reject: missing or empty attribution fails the whole call.
- code — `crates/tn-html-crawl/src/divisions.rs:189-219` — Expose multiple source values: disagreements listed, not resolved.
- code — `crates/tn-ckan-server/src/climate.rs:778-790` — Skip and count unparseable rows.
- code — `crates/tn-ckan-server/src/places.rs:320-378` — Skip with debug log only (silent to the caller).
- code — `crates/tn-tabular/src/mcp.rs:111-150` — Accept with warnings: truncated, partial coverage, uncertain header.
- test — `crates/tn-ins-client/src/observations.rs::an_indicator_with_no_attribution_fails_the_whole_batch` — Passed; reject policy for missing attribution.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed; conflicts are exposed.
- doc — `docs/01-program/SECURITY-MODEL.md:66-70` — States that partial_coverage is added only when sanitising actually removed or truncated text; portal_sourced_text is unconditional.
- code — `crates/tn-html-crawl/src/divisions.rs:369-376` — Reject: duplicated governorate key fails the division call rather than merging rows.

**Assessment.**

The mix is reasonable in individual cases but not a policy: the same kind of failure (a bad row) is rejected, counted, or silently dropped depending on the tool. Quarantine is not applicable to a no-store design; the useful options are reject, accept with warnings and expose-both, and the owner should state which applies to which defect class. Silent skips are the main risk.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: Adopt one rule table: structural failure (cannot attribute, shape changed) rejects with an `upstream_rejected` error; row-level failure accepts the remainder and reports a count and reason in a caveat; source conflicts are exposed, never merged; no silent skip. State that quarantine is not provided because nothing is stored. Alternative: strict rejection on any row defect (simpler, but a single bad row blocks all results from a portal the product does not control).

**Validation.** Decision record plus a conformance test listing each tool's failure class and asserting the caller-visible outcome.

**Related questions.** [Q045](#q045), [Q044](#q044), [Q052](#q052), [Q047](#q047)

**GitHub work.**

- [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194) Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158) Rows dropped by validation are counted and explained in the tool result, not only in logs — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#195](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/195) CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#268](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/268) TabularTable::needs_caveat covers dropped columns and the tn-tabular docs describe the PDF reader — Engineering P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#270](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/270) XLS, XLSX and CSV readers apply the same column, row and text caps — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## 5.2 Provenance and lineage

<a id="q049"></a>

### Q049 — How will every returned record and derived result identify its original source, source version, extraction time, and relevant source location or identifier?

| Field | Value |
|---|---|
| Subcategory | 5.2 Provenance and lineage |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Envelope-level provenance is documented as an invariant in ARCHITECTURE.md, but no document decides record-level provenance, source version or extraction-time semantics for derived results, so UNDECIDED for the question as asked. Portal, URL and retrieved_at exist per result (PARTIAL: no per-record, no source version, search hits lack it). TEST_VERIFIED for the envelope behaviour by passed tests; the owner must decide the target.

**Current state (fact).**

Every structured tool returns `source` with `portal`, an optional redacted `url` and `retrieved_at` (RFC 3339 UTC) (`crates/tn-mcp-common/src/envelope.rs:264-277`). The URL is a required positional argument of `ResultEnvelope::for_portal` and a conformance lexical test checks no server builds its own provenance (`crates/tn-mcp-common/src/envelope.rs:347-356`; `tests/conformance/tests/provenance.rs::no_server_builds_its_own_provenance`; passed). The CKAN test `every_record_is_cited_by_a_url_that_names_it` passed. Provenance is per result, not per record: a page of rows carries one source block. For INS the source URL is the portal base for every call (`crates/tn-ins-client/src/server.rs:1285-1301`), but each series line carries its indicator's attribution (sources, unit, methodology, timestamp) which the code makes mandatory (`crates/tn-ins-client/src/observations.rs:1131-1224`; `elements.rs:63-78`; test `no_tool_can_emit_an_observation_without_attribution` passed). Harvested catalogue copies name their original publisher host in a caveat (test `a_harvested_copy_says_where_its_original_is` passed). Extraction time is the call time, except cached-hit paths: after a failed refresh `retrieved_at` is back-dated and a `stale` caveat added, but a fresh-window hit is stamped now (`crates/tn-cache/src/entry.rs:40-56`, confirmed review [CR-016](code-review.md#cr-016)). Not provided: any source version, ETag, checksum or revision (see absence), the portal's own last-update as freshness (CKAN `metadata_modified` is passed through as a metadata date, `crates/tn-ckan-client/src/models.rs:123-132`), and provenance on `search` hits (`crates/tn-mcp-common/src/discovery.rs:76-80` has no source field for hits; `fetch` carries `DocumentMetadata`, `:108-120`). The `source.url` for CKAN actions has query removed (`crates/tn-mcp-security/src/redact.rs:98-110`), so a record's identifying query is not always recoverable from the URL.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:264-277` — Provenance struct: portal, optional URL, retrieved_at only.
- code — `crates/tn-mcp-common/src/envelope.rs:347-356` — for_portal makes the URL a required argument.
- code — `crates/tn-ins-client/src/observations.rs:1131-1224` — INS series carry mandatory per-indicator attribution; missing attribution fails the call.
- code — `crates/tn-mcp-common/src/discovery.rs:76-120` — Search hits have no provenance field; fetch carries DocumentMetadata with portal, retrieved_at, caveats.
- code — `crates/tn-cache/src/entry.rs:40-56` — Fresh cache hits have no age, so retrieved_at is call time (confirmed review finding [CR-016](code-review.md#cr-016)).
- test — `tests/conformance/tests/provenance.rs::no_server_builds_its_own_provenance` — Passed; lexical check that provenance is built only through the named constructors.
- test — `crates/tn-ckan-server/src/server.rs::every_record_is_cited_by_a_url_that_names_it` — Passed; CKAN results cite a URL naming the document.
- test — `crates/tn-ins-client/src/server.rs::no_tool_can_emit_an_observation_without_attribution` — Passed; INS tool output schema cannot omit attribution.
- test — `crates/tn-ckan-server/src/server.rs::a_harvested_copy_says_where_its_original_is` — Passed; harvested copies name the original host.
- doc — `docs/01-program/ARCHITECTURE.md:34` — Invariant: one result envelope and one caveat vocabulary.
- doc — `docs/02-server-specs/MCP-03-ins-dataportal-3.md:44-48` — INS attribution invariant: no observation payload without source attribution; satisfied structurally.
- absence — `grep -rniE "source_version|etag|content_hash|if-none-match" --include=*.rs crates servers` — 0 lines: no source version, ETag or content hash is captured anywhere in code.

**Assessment.**

Result-level source and time are consistently present and enforced by construction, which is a strength. Gaps: per-record identity (the page carries one source), source version/revision, the portal's own data update time, and provenance on search hits; INS cites only the portal base URL plus attribution text. Cached-hit timestamps overstate freshness. The `redact_url` query stripping protects secrets but loses the identifying query (inference: the call arguments are not echoed, so a result cannot be reproduced from `source` alone, which matters for citations).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) Fix the fresh-hit timestamp. (2) Add portal-supplied update indicators (Last-Modified, CKAN `temporal_endDate`, INS timestamp) to provenance when available, null otherwise. (3) Echo the request identifiers (dataset id, resource id, cube, indicator keys, offset) in provenance so a record can be re-fetched. (4) Give search hits portal id and retrieval time. Not proposed: per-record provenance, since a window shares one source; document that fact. Alternative: content hash of fetched file (stronger evidence, extra cost and a legal/data-stewardship question about retaining hashes).

**Validation.** Extend provenance conformance test to assert retrieved_at semantics and presence of request identifiers; fixture tests per family; review of one sample answer per server.

**Related questions.** [Q050](#q050), [Q052](#q052), [Q044](#q044), [Q053](#q053), [Q056](#q056)

**GitHub work.**

- [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time — Bug P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165) Row-returning results state the covered period, declared update cadence and the source's own update indicator — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#166](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/166) Search hits identify their portal and retrieval time and carry caveat fields like other tool results — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#282](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/282) Catalogue declared period reports an unknown bound as absent, not as year 0 — Bug P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q050"></a>

### Q050 — How will transformation lineage be recorded so that normalized, enriched, linked, and aggregated results can be traced back through each processing step?

| Field | Value |
|---|---|
| Subcategory | 5.2 Provenance and lineage |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document decides lineage recording, so UNDECIDED. No lineage record or step list is produced anywhere, so NOT_IMPLEMENTED; verified by tracing the transformations and a search that finds no lineage construct. Whether lineage is wanted given a thin pass-through design is a product decision.

**Current state (fact).**

No transformation lineage is recorded. A grep for `lineage` in code finds nothing (the `methodolog` hits are INS indicator metadata fields). The transformations that exist are few and fixed per tool: text sanitising (hidden characters removed; flagged by a `partial_coverage` caveat only when something was removed, `docs/01-program/SECURITY-MODEL.md:66-70`); INS grouping of observations into series with labels attached from cached dimension elements (`crates/tn-ins-client/src/observations.rs:1131-1224`); the Interior division join across four datasets with disagreements listed (`crates/tn-html-crawl/src/divisions.rs:189-219`, `:288-515`); haversine distance and coordinate filtering for places (`crates/tn-ckan-server/src/places.rs:228-234`, `:320-378`); decimal-comma and date handling in climate (`crates/tn-ckan-server/src/climate.rs:339-392`); spreadsheet parse with inferred types, truncation and header guess (`crates/tn-tabular/src/parse.rs`, `table.rs`). Each is visible to a caller only through the output itself or a caveat; there is no step list, no transformation identifier, and no record linking an output to input fragments. There is no normalisation across sources, enrichment, entity linkage or aggregation to trace: the verified-absence table in the current-state description lists canonical model, record linkage, joins and aggregation as absent (greps below).

**Evidence.**

- absence — `grep -rniE "lineage" --include=*.rs crates servers` — No output: no lineage concept in code.
- absence — `grep -rniE 'record linkage|entity resolution|levenshtein|jaro|strsim|edit distance' --include=*.rs --include=Cargo.toml crates servers` — 0 lines when re-run: no linking or entity-resolution step exists to trace.
- code — `crates/tn-html-crawl/src/divisions.rs:189-219` — The one multi-source assembly; it lists disagreements and which slug stated each figure, the closest thing to lineage.
- code — `crates/tn-ins-client/src/observations.rs:1131-1224` — INS grouping and labelling step; keeps raw period and raw value to allow tracing back.
- code — `crates/tn-ckan-server/src/places.rs:320-378` — Filtering step with no record of what was removed.
- doc — `docs/01-program/SECURITY-MODEL.md:66-70` — Only documented transformation disclosure: partial_coverage caveat when sanitising removed or truncated text.

**Assessment.**

Given a stateless pass-through server that does little more than clean, window and group, formal lineage would be mostly overhead; the practical need is that each output says which transformations touched it. Today that is true only for sanitising, truncation and header guessing. If cross-source linking or aggregation is added later (see #82 capability expansion, TOOL-22 in the prior audit), lineage becomes necessary and cheaper to design in first (inference).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: For now document, per tool, the fixed list of transformations in the tool description and a single reference page, and keep raw values alongside parsed ones (as INS does). Decide, before any aggregation or cross-source join tool is built, whether results carry a `transformations` list (identifiers such as sanitised, windowed, grouped, joined) in the envelope. Alternative: full step-level lineage objects; rejected for now as disproportionate to a no-store design.

**Validation.** A reference page generated from or checked against tool schemas; a conformance test that any tool that transforms values beyond sanitising declares it; design review before the first aggregation tool.

**Related questions.** [Q051](#q051), [Q049](#q049), [Q052](#q052), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060)

**GitHub work.**

- [#185](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/185) Per-tool inventory of the transformations applied between source and result — Documentation P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q051"></a>

### Q051 — How will calculation definitions, assumptions, and methodologies be versioned and made discoverable for derived indicators and analytical results?

| Field | Value |
|---|---|
| Subcategory | 5.2 Provenance and lineage |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_APPLICABLE` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document says whether derived indicators will exist, so UNDECIDED. Implementation is NOT_APPLICABLE today because the product computes no derived indicators or analytical results (verified by search), so there is no calculation to version; the scope decision belongs to the owner.

**Current state (fact).**

The product has no derived indicators. Tools return rows, table descriptions, INS series and catalogue records, never computed aggregates; greps for aggregation, group-by, formula or derived values find only comments (see absences). The only computed values are distance in kilometres for place search (`crates/tn-ckan-server/src/places.rs:228-234`), counts (`matched`, `unparseable_values`, division counts), and series grouping. INS methodology is passed through as the portal's own text: `Attribution` carries `sources`, `methodology`, `unit` and `timestamp` per indicator element (`crates/tn-ins-client/src/elements.rs:21-78`; the INS series line shows sources, unit and a timestamp via `describe`; the methodology field is stored but `describe` does not print it), so a caller does not get the INS methodology text in the observation response unless the indicator search tool returns it (not established here). There is no versioning of any calculation definition. The tool surface itself is versioned: tool schemas are compared against golden files and changes follow the COMPATIBILITY.md semver table (`docs/01-program/COMPATIBILITY.md:150-195`), which governs output field changes, not statistical methodology. Equipped to answer: Data Steward and Product Owner (scope).

**Evidence.**

- absence — `grep -rniE '\bjoin(s|ed)? (across|between) datasets|group_by|groupby|aggregat' --include=*.rs crates servers` — Eight lines, all comments (the current-state description records the same result); no aggregation in code.
- absence — `grep -rniE "indicator_definition|computed (value|indicator)|formula" --include=*.rs crates servers` — Five lines: three comments about spreadsheet formulas never being evaluated (parse.rs:22, :583) and place-distance comments; no indicator-definition construct.
- code — `crates/tn-ins-client/src/elements.rs:21-78` — INS methodology is a pass-through attribute of an indicator element; describe() prints source, unit and timestamp but not methodology.
- code — `crates/tn-ckan-server/src/places.rs:228-234` — Haversine distance: the only computed quantity beyond counts.
- doc — `docs/01-program/COMPATIBILITY.md:150-195` — Versioning rules cover the tool and output schema, not analytical definitions.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — M20 capability expansion epic; DataStore range or aggregate queries were recorded as TOOL-22 needing an owner decision.

**Assessment.**

The question is forward-looking: nothing is wrong today, but the INS methodology note exists in the data and is not carried through to observation answers, which weakens interpretation of statistical series (assessment from reading `describe`; whether the indicator-search tool returns it was not traced). If indicators are ever derived (rates, per-capita, change over time), definitions must be addressable by id and version, otherwise two answers cannot be compared.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: Record a decision that derived indicators are out of scope for the current product line, or in scope with a definition registry (id, version, formula text, inputs, assumptions, owner) exposed through a tool and cited in results. In the meantime surface the INS methodology text where an observation is shown. Alternative: keep the server as a pure retrieval layer and leave calculations to the calling model with an explicit caveat.

**Validation.** Decision record; if in scope, a registry test that every derived output cites a definition id and version resolvable by a tool.

**Related questions.** [Q050](#q050), [Q052](#q052), [Q049](#q049)

**GitHub work.**

- [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q052"></a>

### Q052 — How will the MCP communicate source attribution, data-quality caveats, confidence, and known limitations without obscuring the underlying evidence?

| Field | Value |
|---|---|
| Subcategory | 5.2 Provenance and lineage |
| Decision status | `DECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** The envelope, six-caveat vocabulary and mandatory INS attribution are documented as rules (ARCHITECTURE.md invariant, COMPATIBILITY.md caveat contract, MCP-03 spec), so DECIDED for the mechanism; confidence and licence attribution are not covered. Implemented for envelope caveats and INS attribution but missing for confidence, licence, search hits and silent omissions, so PARTIAL; behaviours cited are test-verified by passed tests.

**Current state (fact).**

Mechanism: structured results carry `data`, `source`, `caveats` (tagged) and `warnings` (the same caveats as sentences), mirrored in structured content and text so clients reading either see them (`crates/tn-mcp-common/src/envelope.rs:23-78`, `:264-317`). Caveats are `stale`, `truncated`, `uncertain_header`, `partial_coverage`, `plaintext_transport`, `portal_sourced_text`; adding a variant is a documented minor bump and clients are told to read unknown caveats as 'something is qualified' (`docs/01-program/COMPATIBILITY.md:180-195`). Attribution: INS refuses to return a value without its indicator's sources, unit and timestamp (`crates/tn-ins-client/src/observations.rs:1155-1168`; test `an_indicator_with_no_attribution_fails_the_whole_batch` passed); harvested CKAN copies carry the original publisher in a caveat; CKAN dataset detail returns the portal's licence text (`crates/tn-ckan-server/src/server.rs:930-934`) but search results carry no licence field (`crates/tn-ckan-server/src/catalog.rs:168-210`). Evidence is not obscured: raw INS text is kept next to parsed numbers and conflicts are listed, not merged (`crates/tn-ins-client/src/observations.rs:109-161`; `crates/tn-html-crawl/src/divisions.rs:214-219`). Limitations are documented outside the response in `docs/04-ops-reference/KNOWN-LIMITATIONS.md`. Gaps: no confidence value of any kind (grep below); the `search` tool omits failed portals with only a log line and returns an empty list on total failure (`crates/tn-ckan-server/src/server.rs:1163-1175`); `search` hits carry no source or caveats (`crates/tn-mcp-common/src/discovery.rs:76-80`); the INS attribution line prints the dictionary timestamp as `updated` next to figures (review [CR-121](code-review.md#cr-121)); `partial_coverage` is reused for non-coverage events such as a clamped limit (`crates/tn-mcp-common/src/instrument.rs:578-585`); an uncertain header on high-confidence misparses is not raised ([CR-009](code-review.md#cr-009)).

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:23-78` — Six-variant caveat vocabulary.
- code — `crates/tn-mcp-common/src/envelope.rs:264-317` — Envelope with source, caveats and warnings sentences.
- code — `crates/tn-ckan-server/src/server.rs:1163-1175` — search omits failed portals and logs only; no caveat reaches the caller.
- code — `crates/tn-ins-client/src/elements.rs:63-78` — INS attribution line: source, unit, updated timestamp.
- code — `crates/tn-ckan-server/src/catalog.rs:168-210` — Catalogue search summary has no licence field.
- code — `crates/tn-mcp-common/src/instrument.rs:578-585` — partial_coverage reused for clamped limits (overloaded tag).
- test — `crates/tn-ins-client/src/observations.rs::an_indicator_with_no_attribution_fails_the_whole_batch` — Passed; attribution is mandatory.
- test — `crates/tn-ins-client/src/server.rs::no_tool_can_emit_an_observation_without_attribution` — Passed; schema-level attribution guarantee.
- test — `tests/conformance/tests/provenance.rs::no_server_builds_its_own_provenance` — Passed; one constructor path for provenance.
- doc — `docs/01-program/COMPATIBILITY.md:180-195` — Caveat variants are contract; new variants are minor; unknown caveats mean qualified.
- doc — `docs/01-program/ARCHITECTURE.md:34` — One result envelope, one caveat vocabulary invariant.
- absence — `grep -rniE "confidence" --include=*.rs crates servers | grep -vi header` — Only header-confidence code and comments; no confidence value for data.

**Assessment.**

The caveat mechanism is a sound, disciplined foundation (single vocabulary, versioned contract, raw evidence preserved). It under-delivers on: confidence (none besides header guess), licence and reuse attribution outside CKAN detail (legal terms need Legal Counsel review per source), silent omissions in `search`, and a six-tag vocabulary too coarse for the range of conditions found (partial_coverage is free text and overloaded). Whether models actually weigh the caveats was not measured (no evaluation exists; see prior audit TOOL-27, open in #83).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: Keep the envelope and extend it minimally: (1) caveat on `search` for omitted portals and provenance on hits; (2) split overloaded partial_coverage into specific variants (clamped limit, dropped rows, omitted source) as a minor bump; (3) add licence and attribution text as a structured field where the source states it, after Legal Counsel and Data Steward set per-source terms; (4) do not invent a numeric confidence score: expose measurable signals only. Alternative: a single `quality` object (see Q044). Trade-off: more variants versus client-side complexity.

**Validation.** Conformance tests per new caveat; an evaluation set measuring whether a model's final answer states the caveat (links to #83); Legal Counsel sign-off on attribution text per source.

**Related questions.** [Q044](#q044), [Q046](#q046), [Q048](#q048), [Q049](#q049), [Q053](#q053), [Q054](#q054)

**GitHub work.**

- [#166](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/166) Search hits identify their portal and retrieval time and carry caveat fields like other tool results — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured — Decision P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## 5.3 Temporal semantics and historical data

<a id="q053"></a>

### Q053 — How will the system distinguish publication date, collection date, reporting period, effective date, source modification date, extraction date, and last synchronization date?

| Field | Value |
|---|---|
| Subcategory | 5.3 Temporal semantics and historical data |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document defines a date vocabulary across sources (UNDECIDED); the only recorded date decisions are narrow (Environment Last-Modified refused, COMPATIBILITY.md:478; the product's own figures dated, #68 item 27). Some source dates are passed through but the seven concepts are not distinguished (PARTIAL). Traced in code and fixtures (CODE_VERIFIED). Choosing the vocabulary is a product/data-stewardship decision.

**Current state (fact).**

The product is a live reader: it fetches from a portal at call time and has no ingestion or synchronisation job; its only copies of portal data are bounded TTL caches (24 h for parsed files, 12 h for crawl indexes, plus grace) that are not a data store, so there is no 'last synchronisation date' to distinguish (docs/05-architecture/state-and-cache-policy.md:14-20; crates/tn-cache/src/policy.rs:141-198; no scheduler in the code, see the absence grep). What exists is a handful of passed-through dates. (1) Every structured result carries `retrieved_at`, the fetch time in RFC 3339 UTC; a stale cache hit back-dates it (`crates/tn-mcp-common/src/envelope.rs:264-276`, `:385-406`; test `a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` passed). (2) CKAN `metadata_created` and `metadata_modified` are exposed as `created` and `last_modified`; the client's own doc comment says the first is the record date, not the collection date, and the second is 'not a freshness signal' (`crates/tn-ckan-client/src/models.rs:123-132`, `crates/tn-ckan-server/src/server.rs:1656-1664`). (3) `temporal_startDate`, `temporal_endDate` and `temporal_frequency` are modelled and returned by `get_dataset_metadata` (`crates/tn-ckan-client/src/models.rs:170-183`, `server.rs:1666-1676`); search results carry only frequency and last_modified (`crates/tn-ckan-server/src/catalog.rs:196-209`). (4) INS indicators carry a portal timestamp that is rendered as 'updated ...' inside the attribution sentence (`crates/tn-ins-client/src/elements.rs:65-77`); dimension summaries also carry a `last_updated` (`crates/tn-ins-client/src/server.rs:106-108`). (5) Interior returns a free-text temporal coverage scraped from the page icon (`crates/tn-html-crawl/src/interieur.rs:440-452`). The prior note that dates are not normalised (CKAN naive ISO text, Interior YYYY/MM/DD, INS period codes) is consistent with the code. No field is named or documented as publication date, effective date, reporting period or extraction date, and the Environment XLSX tools carry none, by a recorded decision: COMPATIBILITY.md refuses to expose the workbooks' HTTP Last-Modified because all seven share one deploy stamp, which a model would misread as a revision date (docs/01-program/COMPATIBILITY.md:478). Issue #68 item 27 records an owner decision that the product's own recorded figures and pinned maps carry their measurement/validation dates; that concerns the product's figures, not source dates.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:264-276` — Provenance has portal, optional URL and retrieved_at only; no source-date fields.
- test — `crates/tn-mcp-common/src/envelope.rs::a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` — Passed in test_all.log: retrieved_at is the fetch time and is back-dated for stale cache hits.
- code — `crates/tn-ckan-client/src/models.rs:123-132` — Comment states metadata_created is the record date not the collection date and metadata_modified is not a freshness signal.
- code — `crates/tn-ckan-client/src/models.rs:170-183` — temporal_startDate/EndDate/frequency are the only period fields modelled.
- code — `crates/tn-ckan-server/src/server.rs:1656-1676` — get_dataset_metadata output exposes created, last_modified, temporal start/end and frequency as portal strings.
- code — `crates/tn-ins-client/src/elements.rs:65-77` — The indicator element's TIMESTAMP is rendered only as 'updated <ts>' text inside the attribution line, when the portal states one.
- code — `crates/tn-html-crawl/src/interieur.rs:440-452` — Interior 'temporal coverage' is whatever text follows the calendar icon.
- absence — `grep -rniE 'cron|scheduler|tokio_cron|background (sync|ingest)|periodic(ally)? (sync|refresh)' --include=*.rs crates servers` — Only the substring in 'acronym' (two lines in environnement_server.rs); no synchronisation job exists, so no last-sync date can exist.
- doc — `docs/05-architecture/state-and-cache-policy.md:14-20` — States the MCP servers are stateless (no per-connection business state); section heading says the caches are the exception.
- code — `crates/tn-cache/src/policy.rs:141-198` — Cache presets: parsed files 24 h + 24 h grace, INS catalogue 24 h + 12 h, crawl indexes 12 h + 12 h; INS observations never cached. Caches are bounded, not an ingestion store.
- doc — `docs/01-program/COMPATIBILITY.md:478` — Recorded decision not to build getfilemetadata: the Environment workbooks' shared Last-Modified is a deploy stamp, not a revision date; a narrow, source-specific date decision.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decision item 27 (checked, 2026-12-11): tool output carries measurement dates for the server's own recorded figures and map_validated_at for pinned maps. A narrow decision about the product's own figures; it does not define source publication, period or modification dates.

**Assessment.**

Adequate for a stateless pass-through reader that does not claim to model time, but it does not answer the question: a model reading `last_modified` can mistake a metadata-edit date for a data date, which the code comments themselves warn against. Dates are strings in three formats with no time zone for CKAN, so ordering or comparison across sources is not reliable (inference). Only get_dataset_metadata exposes the period fields; row-returning tools do not carry the dataset's period. The concepts publication/effective/extraction are not separable at source in many portals, so some cannot be supplied at all; that limit should be stated rather than implied.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (not decided): record a short decision naming which date concepts the product will expose, the field name for each, and for each source which can be supplied (retrieved_at everywhere; source_modified where stated; period start/end where stated; update cadence where stated), with an explicit 'not stated by the source' marker instead of silent omission. Keep `retrieved_at` as the only extraction/fetch date, and drop 'synchronisation date' from the product vocabulary unless an ingestion layer is ever added (alternative: add it with that layer). Trade-off: more fields per result cost context budget; put the full set only on metadata calls and a compact period/last-update pair on row results.

**Validation.** Decision record reviewed by the Data Steward and Product Owner; conformance test that every dataset-level tool schema carries the agreed fields; a golden test over fixtures from each portal showing populated and 'not stated' cases.

**External sources.**

- Government Decree no. 2021-3 of 6 January 2021 on open public data (Arabic text) — DCAF legislation database — <https://legislation-securite.tn> — retrieved 2026-12-11

**Related questions.** [Q056](#q056), [Q054](#q054), [Q246](04-canonical-data-model-and-semantic-interoperability.md#q246), [Q052](#q052)

**GitHub work.**

- [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) Decide a date vocabulary that separates source period, source update time and retrieval time — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q054"></a>

### Q054 — How will historical snapshots, revisions, corrections, retroactive changes, and time-valid relationships be represented?

| Field | Value |
|---|---|
| Subcategory | 5.3 Temporal semantics and historical data |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document decides whether history is in scope (UNDECIDED); no snapshot, revision or validity mechanism exists (NOT_IMPLEMENTED), shown by absence searches and the stateless design (CODE_VERIFIED). Whether to add history is a product decision.

**Current state (fact).**

The system keeps no historical store. The servers are stateless readers; caches are keyed values with a TTL and a stale grace period of at most hours, and a value older than ttl plus grace is discarded (`docs/05-architecture/state-and-cache-policy.md:72-98`). Each call returns whatever the portal serves at that moment. There is no field for a dataset revision, no CKAN activity or version fetch, no record of what an earlier call returned, no `as_of`, `valid_from` or `valid_to`, and the administrative-division join has no validity-period or version field for any unit (a search of crates/tn-html-crawl/src for validity, version or boundary-change terms finds none). INS series are returned oldest-first by period, so they carry the period of each value but not the vintage of the estimate (`crates/tn-ins-client/src/server.rs:243-252`: queries select by year window; no vintage argument). The national decree on open data requires bodies to publish persistent URIs for each version of a dataset and change documentation (external, Arts. 22-23), but no code reads or exposes version URIs. Corrections and retroactive changes at the portal are therefore invisible: the caller sees only the current text.

**Evidence.**

- absence — `grep -rniE 'as_of|valid_from|valid_to|point.in.time|time.travel|bitemporal|historical version|package_revision|activity_list' --include=*.rs crates servers` — Two unrelated hits only (a metrics snapshot comment and a test name containing 'valid_token'); no history or validity concept.
- doc — `docs/05-architecture/state-and-cache-policy.md:72-98` — Cache serves stale only inside a bounded grace period and never beyond it; it is not a history.
- doc — `docs/05-architecture/repo-architecture.md:170` — Documents CKAN discovery and row queries as stateless by default.
- code — `crates/tn-ckan-client/src/models.rs:123-139` — Dataset model has no revision, version or validity fields; only record created/modified dates.
- code — `crates/tn-mcp-common/src/envelope.rs:301-317` — Result envelope has no version or as-of field.
- external — <https://legislation-securite.tn> — Decree 2021-3 Arts. 22-23 (Arabic text read, researcher's translation): persistent URIs for the latest and for each version of a dataset and change documentation with each version; interpretation requires legal review.
- absence — `grep -rniE "valid(ity)? (period|from)|no version|as of|validated_at|redécoup|redistrict|boundar(y|ies) change" crates/tn-html-crawl/src/divisions.rs crates/tn-html-crawl/src/*.rs` — No output: the division join carries no validity period or version for any unit.

**Assessment.**

For a live pass-through reader, absence of history is coherent, but it means the product cannot represent corrections, retroactive changes or relationships valid over time, and a user asking a time-sensitive question cannot tell whether a figure was revised. This is a limit to state in documentation, and a design question if the product ever stores data (e.g. snapshots for reproducibility). Inference: the decree's version-URI requirement could in some portals make older versions fetchable, but this has not been checked against a live portal from this environment (portals unreachable).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (not decided): (1) decide explicitly that the current product is 'current view only' and state it in the tool descriptions and README; (2) if reproducible or historical answers become a requirement, evaluate first using portal-provided versions (CKAN resource/version URIs where portals publish them, INS vintages if exposed) before building any snapshot store; (3) if a store is built, use bitemporal fields (valid time and recorded time) and a documented correction policy. Alternatives: snapshot-on-demand export by the caller; external archive. Trade-off: any store changes the stateless design, adds retention and licence questions (see Q058).

**Validation.** Decision recorded in an ADR; if history is out of scope, a documentation test that the 'current view only' statement is in README and tool descriptions; if in scope, a design review and a test showing two retrievals of a corrected fixture are distinguishable.

**External sources.**

- Government Decree no. 2021-3 of 6 January 2021 on open public data (Arabic text) — DCAF legislation database — <https://legislation-securite.tn> — retrieved 2026-12-11

**Related questions.** [Q055](#q055), [Q053](#q053), [Q056](#q056), [Q058](#q058)

**GitHub work.**

- [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q055"></a>

### Q055 — How will users query data as it was known at a past point in time versus data currently believed to describe that historical period?

| Field | Value |
|---|---|
| Subcategory | 5.3 Temporal semantics and historical data |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document decides on as-known versus as-now queries (UNDECIDED); no tool parameter or storage supports it (NOT_IMPLEMENTED), confirmed by searching tool arguments and code (CODE_VERIFIED); depends on the Q054 scope decision.

**Current state (fact).**

Users cannot query 'as known at time T'. Every tool answers from the portal's present state. The only time-related inputs found are filters on the data's own period or on cache behaviour, not on knowledge time: the CKAN search supports place and format filters and DataStore row queries, and the INS observations tool takes period coverage as part of the query. None accepts an `as_of`, `known_at` or `revision` argument (see absence grep). Because nothing is stored, there is no record of what was believed earlier; the 'currently believed' view is the only one, and for a stale cache hit the answer is the cached value labelled with its age, not a historical view (`crates/tn-mcp-common/src/envelope.rs:385-406`). INS observations carry the period of each value (annual `YEARS:2000` style codes turned into labels) which lets a caller ask about a historical period, as distinct from historical knowledge; this is the 'describes that historical period' half of the question and it works to the extent the portal still serves the period.

**Evidence.**

- absence — `grep -rniE 'as_of|known_at|valid_at|revision|vintage|point.in.time' --include=*.rs crates/tn-mcp-common crates/tn-ckan-server crates/tn-ins-client crates/tn-html-crawl` — Only hits are comments about MCP protocol revisions; no tool argument or field for knowledge time, vintage or data revisions.
- code — `crates/tn-mcp-common/src/envelope.rs:385-406` — Stale cache hit is back-dated and labelled; it is a cached current value, not a historical view.
- code — `crates/tn-ins-client/src/server.rs:243-252` — get_ins_observations takes from_year/to_year (the data's period); no argument selects a vintage or knowledge time.
- doc — `docs/05-architecture/state-and-cache-policy.md:14-20` — Servers are stateless; no store of past answers.

**Assessment.**

Valid-time queries (data about a past period) work only as far as the portal serves that period; transaction-time queries (what was published when) are impossible without a store or portal-provided versions. A model may present a figure as 'the figure for 2019' without knowing it has since been revised, and the caller cannot detect that (inference). For audit or reproducibility use cases (journalism, research) this is a limitation worth stating.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (not decided): follow the Q054 decision. If history is out of scope, document that all answers are 'as currently published' and add a caveat line on period-bound answers saying revisions are not tracked. If in scope, introduce an explicit `as_known_at` versus `describes_period` pair of arguments only once a version source exists. Alternatives: recommend that callers archive result envelopes (retrieved_at plus URL) themselves for reproducibility.

**Validation.** ADR plus, if out of scope, a conformance test that tool descriptions state 'current view only'; if in scope, a test retrieving a fixture before and after a simulated correction.

**Related questions.** [Q054](#q054), [Q053](#q053), [Q056](#q056)

**GitHub work.**

- [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q056"></a>

### Q056 — How will the MCP communicate dataset freshness, expected update cadence, and the period actually covered by a dataset or metric?

| Field | Value |
|---|---|
| Subcategory | 5.3 Temporal semantics and historical data |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document defines a freshness/cadence/coverage contract beyond cache staleness rules (UNDECIDED); cache age for stale hits and some cadence/period fields exist but not uniformly (PARTIAL); traced in code and a passing unit test that also shows a fresh cache hit is dated at answer time (CODE_VERIFIED). Resolution needs the Q053 date-vocabulary decision by the Data Steward before the engineering follow-up, so HUMAN_DECISION_REQUIRED.

**Current state (fact).**

What a caller learns today: (1) `retrieved_at` on every structured result; a stale cache fallback back-dates it and adds a `Stale` caveat sentence (`crates/tn-mcp-common/src/envelope.rs:385-406`; test `a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` passed). (2) A cache hit still inside its freshness window (24 h for parsed files and the INS catalogue, 12 h for crawl indexes; `crates/tn-cache/src/policy.rs:141-198`) maps to no stale age (`crates/tn-cache/src/entry.rs:46-51`) and is built as a fresh fetch, so `retrieved_at` shows the call time and no caveat marks the cached age; the same passing test asserts this equivalence. INS observations themselves are never cached, by MCP-03 (`policy.rs:185-187`). (3) CKAN `temporal_frequency` is returned in search results and metadata, `temporal_startDate`/`temporal_endDate` only in metadata (`crates/tn-ckan-server/src/catalog.rs:196-209`, `crates/tn-ckan-server/src/server.rs:1666-1676`); `last_modified` is a metadata date and the client doc says it is not a freshness signal (`crates/tn-ckan-client/src/models.rs:123-132`). (4) INS: per-indicator 'updated' timestamp in attribution when the portal states one, and the age of the catalogue and dimension caches (`crates/tn-ins-client/src/elements.rs:65-77`, `crates/tn-ins-client/src/server.rs:908-934`). (5) Interior: free-text temporal coverage (`crates/tn-html-crawl/src/interieur.rs:440-452`); Environment: nothing. Row-returning CKAN tools do not echo the dataset's period or cadence. There is no comparison of declared cadence against the actual last update, so an overdue dataset is not flagged.

**Evidence.**

- code — `crates/tn-mcp-common/src/envelope.rs:385-406` — from_cache: fresh hit is built as a fresh fetch; only a stale hit is back-dated and given a Stale caveat.
- test — `crates/tn-mcp-common/src/envelope.rs::a_stale_value_dates_itself_from_the_fetch_and_not_from_the_answer` — Passed (test_all.log): a stale hit is back-dated with a Stale caveat, and a fresh cache hit (stale_age None) gets retrieved_at equal to the answer time with no caveat, identical to a direct fetch.
- code — `crates/tn-ckan-server/src/catalog.rs:196-209` — Search summaries carry temporal_frequency and last_modified, not the covered period.
- code — `crates/tn-ckan-server/src/server.rs:1666-1676` — Metadata output carries temporal start, end and frequency as portal strings.
- code — `crates/tn-ckan-client/src/models.rs:123-132` — Documents metadata_modified as not a freshness signal.
- code — `crates/tn-ins-client/src/server.rs:908-934` — INS attribution comes from cached dimension elements (the call also returns the cache age); attribution includes the portal TIMESTAMP when stated.
- code — `crates/tn-html-crawl/src/interieur.rs:440-452` — Interior coverage is scraped free text.
- absence — `grep -rniE 'overdue|expected_update|next_update|update_due|cadence' --include=*.rs crates servers` — No output: no code compares declared update cadence with actual last update or flags an overdue dataset.
- code — `crates/tn-cache/src/entry.rs:46-51` — Freshness::Fresh maps to stale_age None, so from_cache treats a fresh cache hit as a new fetch.
- code — `crates/tn-cache/src/policy.rs:141-198` — Freshness windows: parsed files 24 h, INS catalogue 24 h, crawl indexes 12 h; INS observations never cached.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decision item 27 (checked, 2026-12-11): tool output carries measurement dates for the server's own recorded figures and map_validated_at for pinned maps. A narrow decision about the product's own figures; it does not define source publication, period or modification dates.

**Assessment.**

Partial and uneven. The honest case (stale fallback) is handled and tested; the common case of a cached-but-fresh answer shows the call time as retrieved_at, which overstates currency by up to the cache window (code-verified; impact on a model's reasoning is not testable offline). Cadence and period come only from portal metadata that may be missing or wrong, and are not on row results. The Environment source communicates nothing about period or cadence. No numbers about how often portals actually update exist in the repository.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) record the cache entry's fetch time rather than call time for fresh cache hits (or add an `age_seconds` field), (2) add a compact `period` (start/end where stated) and `update_frequency` to row-returning tool outputs, with 'not stated' markers, (3) add a caveat when declared cadence plus a tolerance is exceeded by the source's own last-update date, with the tolerance a data-steward setting, (4) for sources with nothing (Environment), say so in a caveat. Trade-off: more fields per result; the overdue rule needs a defined notion of a source's last update (Q053).

**Validation.** Conformance test that fetches twice through a cache and compares retrieved_at and caveats; fixture tests per source showing period and cadence present or explicitly not stated; a unit test for the overdue caveat.

**Related questions.** [Q053](#q053), [Q054](#q054), [Q052](#q052), [Q046](#q046), [Q246](04-canonical-data-model-and-semantic-interoperability.md#q246)

**GitHub work.**

- [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165) Row-returning results state the covered period, declared update cadence and the source's own update indicator — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) Decide a date vocabulary that separates source period, source update time and retrieval time — Decision P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#282](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/282) Catalogue declared period reports an unknown bound as absent, not as year 0 — Bug P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#283](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/283) Climate tools state the true UTC bound, the stations left unread and the correct unparseable-value counts — Bug P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## 5.4 Licensing and permissible use

<a id="q057"></a>

### Q057 — What licence, attribution, redistribution, commercial-use, and reuse conditions apply to each source and each derived dataset?

| Field | Value |
|---|---|
| Subcategory | 5.4 Licensing and permissible use |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Legal Counsel |

**Why these statuses.** No repository document states the licence conditions per source or decides how they are handled beyond a README sentence; the one authoritative rule (MCP-03 mandatory INS attribution) covers attribution for one source only (UNDECIDED overall). The CKAN licence string is returned only by one tool (PARTIAL); code and fixtures inspected (CODE_VERIFIED). The conditions are held by the publishers, so resolving them is external and needs legal review.

**Current state (fact).**

The repository states the terms of the data in three README lines: code is Apache-2.0 and the data 'belongs to the Tunisian government agencies ... under their own licences - most commonly Licence Ouverte / Open Licence' (`README.md:1337-1343`). Derived datasets: none are produced or stored; the product returns bounded, sanitised excerpts and a few computed answers (for example the administrative-division join and INS series reshaping), with no licence statement for them. What the recorded fixtures show per source: national catalogue and agridata search records carry the national open public data licence with a licence URL; the harvested national record carries the placeholder `other-open`; transport carries `other-at` ('Other (Attribution)'); openculture carries `other-open` ('Autre (Ouvert)') (`fixtures/ckan/data-gov-tn/package_search_rows1.json:1`, `fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json:10-11`, `fixtures/ckan/transport/package_search_rows1.json:1`, `fixtures/ckan/openculture/package_search_rows1.json:1`). Interior pages state CC BY 3.0 in the footer 'sauf mention contraire' (`crates/tn-html-crawl/fixtures/interieur-listing-2026-08-15.html:913`); the Environment page footer says 'Tous droits reserves' (`fixtures/html/environnement_open_data.html:1241`); INS has a licence page on `www.ins.tn` that was not cited in the repository. In code, only `license_id`/`license_title` are modelled, merged into one string and returned only by `get_dataset_metadata` (`crates/tn-ckan-client/src/models.rs:133-139`, `crates/tn-ckan-server/src/server.rs:930-935`, `:1656-1658`); `license_url` and `isopen` are never read (absence grep). Search results, row tools and the INS, Interior and Environment servers return no licence. External terms (from the publishers' own texts): the national licence permits commercial and non-commercial reuse, redistribution and derived works, and requires producer name and date of last update with no implied endorsement (Arts. 2-4).

**Evidence.**

- doc — `README.md:1337-1343` — Only statement of data terms: 'most commonly Licence Ouverte / Open Licence'; each dataset licence 'returned by get_dataset_metadata'.
- code — `crates/tn-ckan-client/src/models.rs:133-139` — Only license_id and license_title are modelled; absence means the portal recorded none.
- code — `crates/tn-ckan-server/src/server.rs:930-935` — Licence string is title with id fallback, sanitised; placeholder values pass through unchanged.
- code — `crates/tn-ckan-server/src/catalog.rs:168-210` — DatasetSummary (search result) has no licence field.
- absence — `grep -rn 'license_url\|isopen' --include=*.rs crates servers tests` — No hits: the licence URL and open flag the portals send are never read.
- absence — `grep -rniE 'licen[cs]e' --include=*.rs crates/tn-html-crawl/src crates/tn-ins-client/src crates/tn-mcp-common/src crates/tn-tabular/src servers` — No licence handling for INS, Interior, Environment, tabular or envelope code.
- code — `fixtures/ckan/transport/package_search_rows1.json:1` — Transport record carries license_id other-at, title 'Other (Attribution)', no licence URL.
- code — `fixtures/html/environnement_open_data.html:1241` — Environment page footer 'Tous droits reserves'; no reuse licence on the page.
- code — `crates/tn-html-crawl/fixtures/interieur-listing-2026-08-15.html:913` — Interior footer: CC BY 3.0 unported, 'sauf mention contraire'.
- external — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — National licence Arts. 2-4: reuse worldwide, commercial and non-commercial, redistribution and derivative works; attribution of producer and date of last update required; no endorsement implied.
- external — <https://www.ins.tn/conditions-utilisation> — INS licence similar to the national one; Art. 2 includes an intellectual-property assignment clause; applicability to dataportal.ins.tn not established.
- external — <https://www.environnement.gov.tn/open-data> — Page states no licence or terms; footer 'Tous droits reserves'.
- doc — `docs/02-server-specs/MCP-03-ins-dataportal-3.md:105-106` — Spec 'Mandatory invariant': every INS data-bearing response must include source attribution. The only repository rule touching attribution; it covers INS attribution, not licence conditions.

**Assessment.**

Only one source family (national and agridata) shows an operative open licence in the fixtures, and the repository checked one sample record per portal, so the real distribution of licences is not established. Transport and openculture placeholders carry no text; Environment states all rights reserved; INS applicability is unverified. The README sentence is unsupported by any fixture (interpretation). Derived outputs are not addressed at all. Everything about what these terms permit for this product is for qualified legal review, not decided here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: build a reviewed per-source terms register (licence id, text URL, attribution wording in French and Arabic, status) and render the relevant entry in every data-bearing result; correct the README; request written terms from publishers with placeholder or all-rights-reserved terms; have counsel review. Alternatives: return only a link to the source's terms page; restrict the served set to sources with a cleared licence. Trade-off: a register needs upkeep when portals change terms without notice (data.gov.tn terms say they may change at any time).

**Validation.** Legal review sign-off per source; a register with test coverage of every served source; fixture tests that each tool output carries the register entry; periodic re-check of portal terms pages (dated).

**External sources.**

- National open public data licence — data.gov.tn (e-Government Unit) — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — retrieved 2026-12-11
- INS Conditions d'utilisation — Institut National de la Statistique — <https://www.ins.tn/conditions-utilisation> — retrieved 2026-12-11
- Licence page — opendata.interieur.gov.tn — <https://opendata.interieur.gov.tn/article/licence> — retrieved 2026-12-11
- Environment ministry open-data page — Ministere de l'Environnement — <https://www.environnement.gov.tn/open-data> — retrieved 2026-12-11

**Related questions.** [Q058](#q058), [Q059](#q059), [Q247](#q247), [Q249](#q249), [Q250](#q250), [Q052](#q052)

**GitHub work.**

- [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source — Decision P1 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) A machine-readable reuse-conditions register covers every served source and allowlisted resource host — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178) Data-bearing results carry the producer, the licence as published and the source's last-update date — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182) README licence section names the licences actually observed per source instead of 'Licence Ouverte' — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169) Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous — Investigation P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q058"></a>

### Q058 — How will source-specific usage restrictions be represented and enforced when data is combined, transformed, cached, exported, or exposed through paid MCP capabilities?

| Field | Value |
|---|---|
| Subcategory | 5.4 Licensing and permissible use |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Commercial Owner |

**Why these statuses.** No document decides how restrictions are represented or enforced (UNDECIDED); no restriction representation or enforcement code exists (NOT_IMPLEMENTED), verified by absence searches (CODE_VERIFIED). Paid capabilities are a commercial and legal decision.

**Current state (fact).**

No source-specific usage restrictions are represented in code. Combining: the Interior division tool joins two Interior datasets and the INS tools reshape series; no rule checks that the combined sources have compatible terms. Transforming: results are sanitised, truncated and reshaped, and the INS attribution line is kept with each series by construction (`crates/tn-ins-client/src/observations.rs:952-972`; test `no_tool_can_emit_an_observation_without_attribution` passed), which is the only enforced provenance-rights rule in the codebase and it concerns source attribution, not licence conditions. Caching: parsed spreadsheets and crawl indexes are cached in memory (and the INS catalogue optionally on disk) without any licence check (`crates/tn-cache/src/policy.rs:141-198`; INS catalogue on disk when TN_INS_CACHE_DIR is set). Exporting: no export tool exists and the repository's hard rule is read-only against portals (`CONTRIBUTING.md:28-40`). Paid capabilities: none exist; multi-tenant isolation is documented as 'not attempted' and OAuth is not implemented (`docs/01-program/TRANSPORTS.md:70-78`); there is no entitlement, quota or billing code (absence grep). The resource-host allowlist includes municipal and procurement hosts whose terms are unknown, and a tabular read fetches from them under the parent dataset's licence, which may not reflect the host's terms.

**Evidence.**

- absence — `grep -rniE 'paid|subscription|billing|tenant|entitlement|quota' --include=*.rs crates servers` — Hits are only unrelated: governor rate-limit Quota in tn-http client.rs and tn-mcp-remote serve.rs, 'paid' in the sense of request cost in comments, 'subscriptions' in an MCP-capabilities comment, and the 'multi-tenant' not-done note in tn-mcp-remote lib.rs. No billing, tenant or entitlement code exists.
- absence — `grep -rniE 'licen[cs]e' --include=*.rs crates/tn-mcp-common/src crates/tn-cache/src crates/tn-tabular/src crates/tn-html-crawl/src` — No licence-aware logic in the envelope, cache, tabular or crawl code.
- doc — `docs/01-program/TRANSPORTS.md:70-78` — Multi-tenant isolation and OAuth 2.1 are explicitly not implemented.
- doc — `CONTRIBUTING.md:28-40` — Hard rules: read-only to portals, treat portal data as untrusted; no rule about licence conditions.
- code — `crates/tn-ins-client/src/observations.rs:952-972` — Attribution is carried with each series by construction; this is source attribution only.
- test — `crates/tn-ins-client/src/server.rs::no_tool_can_emit_an_observation_without_attribution` — Passed: every INS output schema holds observations only inside attributed lines.
- code — `crates/tn-http/src/allowlist.rs:65-89` — API and resource host allowlists include hosts whose terms were not established.
- issue — [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57) — OAuth 2.1 (identity for hosted access) is an open item; it is a precondition for any entitlement or paid gating and records no licence-aware design.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decision item 19 (open): whether to run a public hosted endpoint, who operates and pays for it, is undecided; no decision about paid or commercial capabilities is recorded.

**Assessment.**

The product has no mechanism that could enforce a source restriction, and the absence is currently harmless because it is free, read-only and offers no paid tier. It becomes a risk the moment a paid or redistributed offering is considered: attribution duties, share-alike or database terms (to be established per source by counsel), and the all-rights-reserved Environment source would need to be handled before any commercial exposure. Inference: with a licence register (Q057) the minimal enforceable controls are a per-result notice and a block on sources in 'unreviewed' or 'blocked' status.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (not decided): represent terms as a register entry referenced by every result (ties to Q057) with fields for attribution text, share-alike flag, commercial-use status and review status; define propagation rules (a combined result carries the union of notices and the most restrictive status); gate any paid capability on 'cleared for commercial use' entries; keep a decision record that no paid tier is offered until counsel has cleared the served sources. Alternatives: serve only cleared sources commercially; offer the paid tier only on access, not on data. Trade-off: restriction metadata must be maintained and may exclude sources.

**Validation.** Counsel sign-off on propagation rules; unit tests combining a cleared and an unreviewed source showing the unreviewed notice propagates; a test that a paid-mode flag refuses sources not marked cleared.

**External sources.**

- National open public data licence — data.gov.tn (e-Government Unit) — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — retrieved 2026-12-11
- INS Conditions d'utilisation — Institut National de la Statistique — <https://www.ins.tn/conditions-utilisation> — retrieved 2026-12-11

**Related questions.** [Q057](#q057), [Q059](#q059), [Q249](#q249), [Q247](#q247), [Q148](11-security-architecture.md#q148)

**GitHub work.**

- [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source — Decision P1 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) A machine-readable reuse-conditions register covers every served source and allowlisted resource host — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119) Decide the rule for combining sources and for any paid capability before one is built — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q059"></a>

### Q059 — How will the product distinguish public accessibility from permission to redistribute, commercialize, or create derivative products from the data?

| Field | Value |
|---|---|
| Subcategory | 5.4 Licensing and permissible use |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Legal Counsel |

**Why these statuses.** No document distinguishes accessibility from permission to redistribute or commercialise (UNDECIDED); the product returns data without any such distinction in output (NOT_IMPLEMENTED), verified in code and README (CODE_VERIFIED); the distinction is a legal and commercial judgement.

**Current state (fact).**

The product treats accessibility as the gate: a host on the allowlist is fetched, and nothing considers permission to reuse. The allowlist is a security control (SSRF and redirect policy), not a rights control (`crates/tn-http/src/allowlist.rs:65-89`). The README tells users that data belongs to the agencies under their own licences and that a licence is returned by `get_dataset_metadata` (`README.md:1337-1343`), but results from other tools, and from the INS, Interior and Environment servers, carry no statement of rights, and the Environment ministry page that links the XLSX files states 'Tous droits reserves' (`fixtures/html/environnement_open_data.html:1241`). The only distinction a caller can draw comes from reading one tool's licence string. External terms show the distinction matters: the national licence grants commercial reuse subject to attribution (Arts. 2-4) while the Environment page grants nothing in terms and the transport/openculture placeholders carry no text. Whether public accessibility alone permits redistribution or derivative products under Tunisian law is a question for qualified legal review, not answered here.

**Evidence.**

- code — `crates/tn-http/src/allowlist.rs:65-89` — Allowlists decide which hosts may be fetched (security), with no reuse-permission attribute.
- doc — `README.md:1337-1343` — Says data belongs to publishers under their licences and points to get_dataset_metadata.
- code — `crates/tn-mcp-common/src/envelope.rs:301-317` — Result envelope has no rights or reuse-permission field.
- code — `fixtures/html/environnement_open_data.html:1241` — Environment source is accessible yet states all rights reserved.
- absence — `grep -rniE 'redistribut|reuse|r[ée]utilis' --include=*.rs crates servers` — Only unrelated hits (tools/list cache-reuse hints in surface.rs); no concept of reuse permission or redistribution status.
- external — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — National licence grants reuse, redistribution and commercial exploitation under Arts. 2-4, i.e. permission comes from the licence, not from accessibility.
- external — <https://www.environnement.gov.tn/open-data> — Accessible page with 'Tous droits reserves' and no reuse licence.

**Assessment.**

Without a rights attribute the product cannot tell a user that something is accessible but not cleared to redistribute; a downstream user (or a model asked to 'republish this dataset') is likely to treat access as permission (inference). This is the same underlying gap as Q057 and Q058 and is best resolved by the register and per-result notices, plus an agreed public-facing statement of what the tool does not grant.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add a 'reuse status' to each register entry (cleared / conditional / unreviewed / not granted) and surface it in results; add a standing sentence in server instructions and README that access through the tool is not a grant of reuse rights and that the source's terms govern. Alternatives: only a link to terms. Wording to be approved by Legal Counsel.

**Validation.** Legal sign-off on wording; fixture test that results from Environment and from placeholder-licence datasets carry 'unreviewed' or 'not granted' reuse status; docs test for the standing sentence.

**External sources.**

- National open public data licence — data.gov.tn (e-Government Unit) — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — retrieved 2026-12-11
- Environment ministry open-data page — Ministere de l'Environnement — <https://www.environnement.gov.tn/open-data> — retrieved 2026-12-11

**Related questions.** [Q057](#q057), [Q058](#q058), [Q247](#q247), [Q249](#q249)

**GitHub work.**

- [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source — Decision P1 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) A machine-readable reuse-conditions register covers every served source and allowlisted resource host — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178) Data-bearing results carry the producer, the licence as published and the source's last-update date — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## Tunisia-specific supplement

<a id="q247"></a>

### Q247 — Which Tunisian laws, regulations, licences, contractual terms, and source-provider conditions may govern collection, processing, combination, commercial access, redistribution, and creation of derivative data products, and which interpretations require qualified legal review?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `DOCUMENTED_ONLY` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Legal Counsel |

**Why these statuses.** No repository decision identifies the governing instruments (UNDECIDED); no legal-compliance mechanism exists (NOT_IMPLEMENTED, established by absence searches over docs). The instrument list itself rests only on external texts read by the research and needs counsel's interpretation, so the substantive answer is documentary (DOCUMENTED_ONLY); resolving it needs authoritative legal sources and qualified review (EXTERNALLY_VERIFIABLE).

**Current state (fact).**

The repository names no Tunisian law, decree, regulator or licence text: a search of the README, SECURITY.md, Claude.md, CONTRIBUTING.md and docs for decree, organic law, terms of use and similar finds no legal reference (absence grep). Instruments identified from external sources, listed as what the texts say, not as conclusions. (1) Government Decree no. 2021-3 of 6 January 2021 on open public data: Art. 11 requires each dataset to be published under an open public data licence that is irrevocable, allows commercial and non-commercial use and requires mention of producer and date; Arts. 3 and 10 put masking of personal data on the publishing body; Arts. 22-23 call for persistent version URIs (Arabic text read; wording is the researcher's translation). (2) National open public data licence (Arts. 2-8): reuse including redistribution and derived information, attribution of producer and last-update date, no implied endorsement, Tunisian law governs. (3) Organic Law 2016-22 on access to information: proactive publication of statistical and other information; exceptions for privacy, personal data and intellectual property; contains no reuse or commercial-use provisions in the copy read. (4) Organic Law 2004-63 on personal data protection and its authority INPDP (relevant to personal data in datasets; see Q148/Q248). (5) Law 99-32 of 1999 on the national statistical system: statistical secrecy, Art. 11 contribution decreed possible for some users, Art. 13 duty of private bodies exploiting statistical information to inform the Conseil National de la Statistique. (6) Law 94-36 on literary and artistic property (copyright). (7) INS 'Conditions d'utilisation' licence, CC BY 3.0 on Interior, 'Tous droits reserves' on the Environment page, and CKAN placeholder licences on transport/openculture. (8) data.gov.tn general terms (producers responsible for content; terms may change without notice). Convention 108/108+ is cited by the decree. Open interpretive questions are listed in the assessment.

**Evidence.**

- absence — `grep -rnIiE 'décret|decret|loi organique|terms of use|conditions d.utilisation|INPDP|2016-22|2021-3' README.md SECURITY.md Claude.md CONTRIBUTING.md docs --include=*.md --exclude-dir=09-archive` — Run in the repository at the audit commit: no output, i.e. no Tunisian legal instrument is named in the product documentation.
- doc — `README.md:1337-1343` — Only data-terms statement; names no instrument.
- external — <https://legislation-securite.tn> — Decree 2021-3 (Arabic text), Art. 11 licence characteristics, Arts. 3 and 10 personal-data masking by publishers, Arts. 22-23 versions; researcher's translation.
- external — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — National licence Arts. 2-8 as extracted from the PDF.
- external — <https://legislation-securite.tn/wp-content/uploads/sites/5/2023/11/Loi-organique-n°-2016-22-du-24-mars-2016-Fr.pdf> — Organic Law 2016-22: proactive publication, exceptions Arts. 24-28; no reuse or commercial provisions in the text read.
- external — <https://www.ins.tn/conditions-utilisation> — INS licence text; relation to dataportal.ins.tn not established.
- external — <https://www.environnement.gov.tn/open-data> — No licence; footer 'Tous droits reserves'.
- absence — `grep -rnIiE 'décret|decret|loi organique|INPDP|2004-63|2016-22|2021-3|droit tunisien|tunisian law' --include=*.md .` — Broader search over every Markdown file: one incidental hit (COMPATIBILITY.md:445, 'the term Tunisian law uses' for an agricultural cooperative name); no legal instrument is named or analysed anywhere.

**Assessment.**

The list is the best available from public texts but is not a legal opinion: the decree text was read in Arabic only, the JORT publication references were not opened, Law 99-32 amendments are unverified, and whether each instrument reaches every source (for example Environment and Interior ministry pages that are not open-data portals) is not established. Interpretive questions for qualified counsel: (a) is an intermediary software operator a reuser under the national licence and what attribution output satisfies Art. 4 for row-level tool outputs; (b) may data under the national licence be combined with CC BY 3.0, INS terms or all-rights-reserved material and under what notice; (c) does Law 94-36 or any database right apply to extraction of rows; (d) does Law 99-32 Art. 13 or a decree under Art. 11 affect redistribution of INS-derived indicators; (e) what duties arise for personal data that publishers nevertheless left in datasets (Law 2004-63); (f) does decree 2021-3 apply to all sources; (g) is the README statement accurate; (h) what disclaimer should accompany the software. Compatibility claims inside the licences (CC-BY, OGL, ODC-BY) are the publishers' own and are untested.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: commission a legal review that answers the interpretive list above and produces a short governing-instruments table kept in docs with review date and reviewer; add a 'not legal advice' notice to the README. Alternatives: seek written clarification from the e-Government Unit (national portal operator) and INS on intermediary reuse. Trade-off: counsel time versus risk of unreviewed commercial exposure.

**Validation.** Signed legal memorandum answering each listed question; the instruments table committed with review date; a docs check that README references it.

**External sources.**

- Government Decree no. 2021-3 of 6 January 2021 on open public data (Arabic text) — DCAF legislation database — <https://legislation-securite.tn> — retrieved 2026-12-11
- National open public data licence — data.gov.tn (e-Government Unit) — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — retrieved 2026-12-11
- Organic Law no. 2016-22 of 24 March 2016 on the right of access to information — DCAF database — <https://legislation-securite.tn/wp-content/uploads/sites/5/2023/11/Loi-organique-n°-2016-22-du-24-mars-2016-Fr.pdf> — retrieved 2026-12-11
- INS Conditions d'utilisation — Institut National de la Statistique — <https://www.ins.tn/conditions-utilisation> — retrieved 2026-12-11
- Licence page — opendata.interieur.gov.tn — <https://opendata.interieur.gov.tn/article/licence> — retrieved 2026-12-11
- Environment ministry open-data page — Ministere de l'Environnement — <https://www.environnement.gov.tn/open-data> — retrieved 2026-12-11

**Related questions.** [Q057](#q057), [Q058](#q058), [Q059](#q059), [Q148](11-security-architecture.md#q148), [Q248](11-security-architecture.md#q248), [Q249](#q249)

**GitHub work.**

- [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source — Decision P1 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182) README licence section names the licences actually observed per source instead of 'Licence Ouverte' — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169) Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous — Investigation P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#183](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/183) Documentation carries a reviewed table of governing instruments and a not-legal-advice notice — Documentation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q249"></a>

### Q249 — How will dataset-specific legal and contractual restrictions be represented through transformations, combinations, caching, exports, returned results, and derived indicators so that permitted and prohibited uses remain traceable?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No decision exists on traceable restrictions through transformations (UNDECIDED); no mechanism carries restrictions beyond a free-text licence on one tool (NOT_IMPLEMENTED), verified by code and absence searches (CODE_VERIFIED); the representation is a design and legal decision.

**Current state (fact).**

Traceability of terms through processing does not exist. The licence string is attached to one output type (`DatasetDetail.license`, `crates/tn-ckan-server/src/server.rs:1656-1658`) and is not copied into the rows returned by DataStore, tabular or PDF tools; the envelope's provenance names the portal, a redacted URL and the fetch time only (`crates/tn-mcp-common/src/envelope.rs:264-276`), so a returned row can be cited to its dataset page but not to its terms. For harvested datasets the national catalogue adds a caveat naming the original publisher host (test `a_harvested_copy_says_where_its_original_is` passed), which helps trace to the original but does not carry its licence, and the harvested record's licence is the placeholder `other-open` (`fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json:10-11`). INS series keep a per-indicator source attribution through reshaping (`crates/tn-ins-client/src/observations.rs:952-972`), but no licence and no 'derived indicator' marker; the administrative-division join and the governorate matching produce derived views with no statement of the underlying sources' terms. Caches hold values without terms; there are no exports. No concept of 'permitted' or 'prohibited' use exists in any type.

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:1656-1658` — Licence appears only in DatasetDetail.
- code — `crates/tn-mcp-common/src/envelope.rs:264-276` — Provenance carries portal, URL, retrieved_at; no terms.
- test — `crates/tn-ckan-server/src/server.rs::a_harvested_copy_says_where_its_original_is` — Passed: harvest caveat names the original host; it shows traceability of origin only.
- code — `fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json:10-11` — Harvested record licence is the placeholder other-open / other-open.
- code — `crates/tn-ins-client/src/observations.rs:952-972` — Attribution preserved through reshaping; no licence or derived marker.
- absence — `grep -rniE 'derived|permitted|prohibited|restriction' --include=*.rs crates/tn-mcp-common/src crates/tn-ckan-server/src crates/tn-ins-client/src` — Only unrelated hits (schemars-derived schemas, a mapping comment); no type or field represents derived status or permitted/prohibited uses.
- doc — `docs/05-architecture/state-and-cache-policy.md:14-20` — Caches hold values keyed for performance; no metadata about terms.
- doc — `docs/02-server-specs/MCP-03-ins-dataportal-3.md:105-106` — Mandatory INS attribution invariant: the only documented rule that something must travel with returned data; it is attribution, not terms.

**Assessment.**

A caller combining several tool results has no machine-readable way to trace which terms apply to the composite, and the repository's own derived views (divisions join, INS reshaping) are not labelled as derived. This is a design gap whose content depends on counsel's answers about combination and derivative rules (Q247); building propagation before those answers risks encoding wrong rules (inference).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: extend provenance with a list of source-terms references (register ids) that every result carries; when a tool combines sources, the result lists all of them and sets a 'derived' flag; cache entries keep the register id so a cached value never loses its terms; reserve a field for counsel-approved 'conditions' text. Sequence after the register (Q057) and counsel review. Alternatives: attach only the strictest notice.

**Validation.** Unit tests that a joined result lists every source id and a 'derived' flag; a cache test showing terms survive a cache round-trip; schema golden updated; counsel review of the rules.

**External sources.**

- National open public data licence — data.gov.tn (e-Government Unit) — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — retrieved 2026-12-11

**Related questions.** [Q057](#q057), [Q058](#q058), [Q059](#q059), [Q247](#q247), [Q250](#q250), [Q052](#q052)

**GitHub work.**

- [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) A machine-readable reuse-conditions register covers every served source and allowlisted resource host — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178) Data-bearing results carry the producer, the licence as published and the source's last-update date — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)
- [#179](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/179) Joined, cached and reshaped results list every contributing source-terms reference and a derived flag — Engineering P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q250"></a>

### Q250 — How will source attribution, licence notices, and reuse conditions be preserved and rendered in Arabic, French, or other required languages, including when source data is transformed or combined?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Legal Counsel |

**Why these statuses.** No document decides required languages for attribution and licence notices; the owner question on audience and languages is open (#68 item 28) (UNDECIDED); INS attribution text and portal-supplied Arabic fields pass through but no licence notice is rendered in any language (PARTIAL); traced in code and fixtures (CODE_VERIFIED). Which languages are required is a legal and product decision.

**Current state (fact).**

No attribution or licence notice is authored by the product in any language: the product's own sentences (caveats, errors, server instructions) are English (`crates/tn-mcp-common/src/envelope.rs:115-135`), and the INS attribution line is built by the product in English around portal text: 'Source: ...; unit: ...; updated ...' with the fallback 'Source: not stated by the portal' (`crates/tn-ins-client/src/elements.rs:65-77`). Portal text is passed through in whatever language the portal supplied, sanitised but not translated or language-tagged; Arabic fields such as `title_ar` and `notes_ar` are flat siblings and are not guaranteed to be Arabic (the harvested fixture's `title_ar` equals the French title, `fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json:44-45`) (`crates/tn-ckan-client/src/models.rs:111-122`). The licence string, when returned, is the portal's title in the portal's language. Interior serves French and Arabic listings; even the Arabic-locale page gives its licence footer in French, and the footer is not read (`crates/tn-html-crawl/fixtures/interieur-listing-ar-2026-12-11.html:914`; absence of licence code). External evidence: the national licence and INS terms were read in French; the Interior licence page has no Arabic version at the time of the research; whether an Arabic version of the national licence exists and which prevails was not established; decree 2021-3 Art. 16 calls for common metadata vocabulary in Arabic and French, English to be provided. No requirement for a language of attribution notices was found in the sources read (not established). Transformations and combinations: attribution is kept per INS series but no notice is composed in a chosen language.

**Evidence.**

- code — `crates/tn-ins-client/src/elements.rs:65-77` — Attribution sentence is composed in English with portal text embedded; fallback 'not stated by the portal'.
- code — `crates/tn-mcp-common/src/envelope.rs:115-135` — Caveat sentences are English-only.
- code — `crates/tn-ckan-client/src/models.rs:111-122` — title_ar and notes_ar are modelled as flat sibling fields documented as Arabic; nothing checks the language.
- code — `crates/tn-ckan-server/src/server.rs:930-935` — Licence returned as the portal's string in its own language.
- code — `crates/tn-html-crawl/fixtures/interieur-listing-ar-2026-12-11.html:914` — Arabic-locale Interior page carries the same CC BY 3.0 footer, written in French ('Sauf mention contraire'); no code reads it.
- absence — `grep -rniE 'licen[cs]e|attribution' --include=*.rs crates/tn-html-crawl/src crates/tn-tabular/src crates/tn-mcp-common/src` — No notice rendering or language selection for licence or attribution outside INS.
- external — <https://opendata.interieur.gov.tn/article/licence> — Interior licence page states CC BY 3.0 (non transposed) in French; Arabic version of the page not available at research time (summariser rendering).
- external — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — National licence text read in French only; Arabic version and prevailing language not established.
- code — `fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json:44-45` — Harvested record's title_ar is identical to the French title, so the 'Arabic' field is not guaranteed to be Arabic.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decision item 28 (open): primary audience and languages (French, Arabic, English) and who reviews Arabic are undecided.

**Assessment.**

Arabic-language users receive English product sentences around portal text, and no licence notice in either language; whether a notice must be given in Arabic or French is not established from the sources read. A faithful approach is to carry the publisher's own notice text verbatim in the language the publisher gave, plus language-tagged fields, rather than machine-translate legal text (inference; translations of legal text are for counsel). Combined results would need a deterministic rule for which languages are shown.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (not decided): the register (Q057) holds the publisher's notice text per language (as published), a language tag, and a link; results render the notice in the language(s) the publisher provided and the caller's language where available, never machine-translated; fixed product phrases ('Source:', 'updated') get French and Arabic variants selected by an optional locale argument. Counsel to confirm whether Arabic text must be shown and which text prevails. Trade-off: extra output size and review effort for translations.

**Validation.** Counsel confirms required languages; fixtures with Arabic and French notices render correctly (including right-to-left markers kept by the sanitiser) in a golden test; a test that a combined result lists each source's notice in its original language.

**External sources.**

- Licence page — opendata.interieur.gov.tn — <https://opendata.interieur.gov.tn/article/licence> — retrieved 2026-12-11
- National open public data licence — data.gov.tn (e-Government Unit) — <https://data.gov.tn/documents/9/Licence_nationale_de_donn%C3%A9es_publiques_ouvertes.pdf> — retrieved 2026-12-11
- Government Decree no. 2021-3 of 6 January 2021 on open public data (Arabic text) — DCAF legislation database — <https://legislation-securite.tn> — retrieved 2026-12-11

**Related questions.** [Q057](#q057), [Q249](#q249), [Q052](#q052), [Q246](04-canonical-data-model-and-semantic-interoperability.md#q246), [Q251](04-canonical-data-model-and-semantic-interoperability.md#q251)

**GitHub work.**

- [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source — Decision P1 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178) Data-bearing results carry the producer, the licence as published and the source's last-update date — Engineering P1 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured | Decision | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q044](#q044), [Q046](#q046), [Q052](#q052) |
| [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159) Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q044](#q044), [Q049](#q049) |
| [#194](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/194) Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045), [Q048](#q048) |
| [#158](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/158) Rows dropped by validation are counted and explained in the tool result, not only in logs | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045), [Q048](#q048) |
| [#195](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/195) CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit | Bug | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045), [Q048](#q048) |
| [#268](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/268) TabularTable::needs_caveat covers dropped columns and the tn-tabular docs describe the PDF reader | Engineering | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045), [Q048](#q048) |
| [#270](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/270) XLS, XLSX and CSV readers apply the same column, row and text caps | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045), [Q048](#q048) |
| [#284](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/284) Place and taxi tools stop silently dropping resources or ignoring location arguments | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045) |
| [#285](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/285) Tabular row tools resolve column names and formats correctly: control characters, count columns | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045) |
| [#292](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/292) Interior delegation tables keep their governorate column when the portal uses row-spanned cells | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045) |
| [#295](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/295) Division join refuses an extra row such as a totals line instead of adding a 25th governorate | Investigation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q045](#q045) |
| [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources | Decision | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q047](#q047) |
| [#165](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/165) Row-returning results state the covered period, declared update cadence and the source's own update indicator | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q049](#q049), [Q056](#q056) |
| [#166](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/166) Search hits identify their portal and retrieval time and carry caveat fields like other tool results | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q049](#q049), [Q052](#q052) |
| [#282](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/282) Catalogue declared period reports an unknown bound as absent, not as year 0 | Bug | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q049](#q049), [Q056](#q056) |
| [#185](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/185) Per-tool inventory of the transformations applied between source and result | Documentation | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q050](#q050) |
| [#111](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/111) Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q051](#q051) |
| [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117) Decide a date vocabulary that separates source period, source update time and retrieval time | Decision | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q053](#q053), [Q056](#q056) |
| [#137](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/137) Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q054](#q054), [Q055](#q055) |
| [#283](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/283) Climate tools state the true UTC bound, the stations left unread and the correct unparseable-value counts | Bug | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q056](#q056) |
| [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118) Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source | Decision | P1 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q057](#q057), [Q058](#q058), [Q059](#q059), [Q247](#q247), [Q250](#q250) |
| [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168) A machine-readable reuse-conditions register covers every served source and allowlisted resource host | Engineering | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q057](#q057), [Q058](#q058), [Q059](#q059), [Q249](#q249) |
| [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178) Data-bearing results carry the producer, the licence as published and the source's last-update date | Engineering | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q057](#q057), [Q059](#q059), [Q249](#q249), [Q250](#q250) |
| [#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182) README licence section names the licences actually observed per source instead of 'Licence Ouverte' | Documentation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q057](#q057), [Q247](#q247) |
| [#169](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/169) Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous | Investigation | P1 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q057](#q057), [Q247](#q247) |
| [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119) Decide the rule for combining sources and for any paid capability before one is built | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q058](#q058) |
| [#183](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/183) Documentation carries a reviewed table of governing instruments and a not-legal-advice notice | Documentation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q247](#q247) |
| [#179](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/179) Joined, cached and reshaped results list every contributing source-terms reference and a derived flag | Engineering | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q249](#q249) |

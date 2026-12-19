# 4. Canonical data model and semantic interoperability

> The README was reorganised on 2026-12-19 (#405). The section numbers (`§ N`) and line numbers it is cited by below are those of the text of the audit date, and are kept as written. Install and connect steps are now in README sections 1 to 4, the tool and portal overview in `## The tools you will use most` and `## The portals`, configuration and remote mode under `## Configuration`, and per-tool detail in [`TOOL-REFERENCE.md`](../../04-ops-reference/TOOL-REFERENCE.md).

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. This document is the single authoritative home of questions Q033 to … (Q033, Q034, Q035, Q036, Q037, Q038, Q039, Q040, Q041, Q042, Q043, Q239, Q240, Q241, Q242, Q243, Q244, Q245, Q246, Q251): 20 questions. Facts, inferences, recommendations and decisions are kept apart: every recommendation here is a proposal until an accountable owner approves it. Index: [README](README.md).

## Scope, ownership and boundaries

This category covers how the product represents the meaning of data that comes from different Tunisian institutions: whether there is one common model, how identifiers, names, places, dates, units, currencies and languages are represented, how terminology and entities are matched across sources, and which reference data (code lists, registries, gazetteers) the product relies on. The product is a live reader that returns each portal's data in that portal's own shape, so most of this category describes what is absent and what the options for a thin shared layer would be.

Question ranges answered here:

- General model and semantics: [Q033](#q033) to [Q043](#q043) (canonical model, representation of common concepts, mapping, terminology, entity identity, relationships, ambiguity).
- Tunisia-specific supplement: [Q239](#q239) to [Q246](#q246) (languages, normalisation, transliteration, administrative geography, reference registries, institutional vocabulary, locale conventions) and [Q251](#q251) (localized test fixtures).

What this category leaves to its neighbours:

- Acquisition of data from portals, parsing and transport belong to category 3.
- Quality measurement, provenance and the meaning of dates and freshness belong to category 5. This category only covers how a date or number is parsed and represented.
- Query execution, indexes and search engines belong to category 6.
- The shape of the response envelope and the tool surface belong to categories 7 and 8.

## Current-state architecture

Fact. There is no canonical cross-source data model. A search of the Rust sources for "canonical", "unified" or "common schema" finds nothing ([Q033](#q033)). Each source family keeps its own shapes. The CKAN client (the client for the open-data portal software used by four of the portals) keeps every field it does not model in a flattened `extra` map (`crates/tn-ckan-client/src/models.rs:183-187`), and datastore columns are used verbatim (`crates/tn-ckan-client/src/models.rs:359-362`).

What is shared across sources is vocabulary for the response, not content: the `DocumentKind` addressing scheme with four kinds (`crates/tn-mcp-common/src/id.rs:78-82`, see [Q033](#q033)), and two small content shapes:

- `Place` (name, latitude, longitude, venue, category, source dataset) for culture and transport places (`crates/tn-ckan-server/src/places.rs:163-185`). It is filled through pinned TOML resource maps (`crates/tn-ckan-server/resources/transport.toml:40-42`); columns that are not mapped are dropped ([Q035](#q035)).
- The `Governorate` table of 24 entries, carrying French, Arabic, alias and portal-published spellings but no code and no validity period (`crates/tn-mcp-common/src/governorates.rs:19-33`). `governorate()` returns nothing rather than guessing, and `same_place()` falls back to folded substring containment when either text is not a governorate (`crates/tn-mcp-common/src/governorates.rs:125-153`).

Text comparison goes through one shared `fold` function that maps French accents, ligatures and Arabic letter variants for comparison only; displayed text is not rewritten (`crates/tn-mcp-common/src/text.rs:138-176`). A probe run during the audit showed that decomposed accents, non-breaking spaces and the Tunisian gaf letter are not handled ([Q240](#q240)).

The only cross-dataset join is the Interior ministry division hierarchy, assembled at run time from four datasets joined by governorate name (`crates/tn-html-crawl/src/divisions.rs:288-300`); it reports a 264 versus 274 delegation disagreement rather than resolving it ([Q039](#q039), [Q043](#q043)). INS (the national statistics institute) elements carry an opaque key and an ISO attribute (`crates/tn-ins-client/src/elements.rs:82-92`), but no tool output links them to the governorate table ([Q040](#q040), [Q243](#q243)).

Numbers: `Cell::as_f64` replaces every comma with a dot before parsing (`crates/tn-tabular/src/table.rs:43-49`). Dates, units and currencies are passed as published ([Q034](#q034), [Q246](#q246)).

Language: Arabic is carried as sibling fields such as `title_ar` (`crates/tn-ckan-client/src/models.rs:116-122`), not as language-tagged values; the only language check is a script test on queries (`crates/tn-html-crawl/src/interieur_server.rs:1366-1369`) ([Q239](#q239), [Q242](#q242)).

Verified absences, each by a repository search recorded in the answer records: no currency or unit conversion ([Q034](#q034)), no taxonomy or code list ([Q037](#q037)), no entity-resolution or edit-distance code ([Q040](#q040)), no query engine ([Q042](#q042)), no validity dates or supersession ([Q043](#q043)), no company, tax, postal or gazette identifier handling ([Q041](#q041), [Q244](#q244)), no Unicode normalisation crate ([Q240](#q240)). Only the tools capability is advertised, so no MCP resources, prompts or completions exist (`crates/tn-mcp-common/src/identity.rs:94-96`, [Q038](#q038)).

## Assessment

Status picture, counted from the twenty answer records of this category: every one is undecided as a decision (20 of 20). Implementation is partial for 14 and not implemented for 6 ([Q033](#q033), [Q037](#q037), [Q041](#q041), [Q042](#q042), [Q244](#q244), [Q245](#q245)). Evidence is test-verified for 5 ([Q240](#q240), [Q241](#q241), [Q242](#q242), [Q246](#q246), [Q251](#q251)) and code-verified for 15. None is both decided and implemented.

Adequacy. The verbatim pass-through default protects source meaning and avoids silent false merges; tests pin the report-not-resolve stance (`crates/tn-html-crawl/src/divisions.rs::two_rows_that_key_alike_are_refused_rather_than_merged`, `crates/tn-mcp-common/src/governorates.rs::a_name_matches_across_scripts_spellings_and_articles`). The cost is that callers meet mixed formats and must interpret each source ([Q033](#q033), [Q034](#q034)).

Material gaps and risks:

- No recorded decision on a target model, so source-specific shapes keep accumulating ([Q033](#q033), [Q035](#q035), [Q036](#q036)).
- Governorates have no stable code; the source comment claims ordering by official codes that are not stored (`crates/tn-mcp-common/src/governorates.rs:59`, [CR-132](code-review.md#cr-132), [TD-096](tech-debt-register.md#td-096), [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82)).
- `fold` does not strip combining marks, so decomposed accents never match ([CR-041](code-review.md#cr-041), [Q240](#q240)); the gaf spelling is unresolved ([Q040](#q040)).
- Substring fallback can assert identity (the probe matched Tunisie to Tunis) and is reachable from a tool filter ([Q039](#q039), [Q241](#q241)).
- Number parsing silently reads "1,234" as 1.234 while "4 069 681" fails ([Q246](#q246)).
- A review finding, rated plausible rather than confirmed, reports that the Interior division join checks only a lower bound on rows, so an extra row such as a total would be read as a 25th governorate ([CR-030](code-review.md#cr-030)). Separately, the Interior dataset reader does not expand row-spanned cells, so most rows of the Arabic sector table that `get_interior_dataset` returns lose their governorate column; that table is not part of the division join ([CR-032](code-review.md#cr-032)).
- Contradiction between spec and code: the INS server specification asks for fuzzy place matching that nothing implements, while a code comment rejects it ([Q241](#q241)).
- Real catalogue records hold French text in `title_ar` fields ([Q239](#q239)), so the field name does not reliably tell the language.
- Existing tests cover governorates well but assert none of the Unicode, number or currency edge cases ([Q251](#q251)).

Whether 264 or 274 delegations is correct, and which code system is authoritative, are not settled by the code and need an authoritative check ([Q043](#q043), [Q243](#q243)).

## Target direction (proposed)

Everything here is a proposal for owner approval; none of it is decided.

Proposed overall direction: keep verbatim source values as the default, and add a thin shared reference layer (geography, periods, units, language tags) beside them rather than a full canonical schema. Alternatives considered are pure pass-through (cheapest, leaves interpretation to clients) and a full canonical schema (strongest for cross-source questions, but high curation cost, requires source and legal verification, and risks lossy mapping). The choice is a product decision tracked by [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122).

Proposed components:

- A versioned gazetteer of governorates, delegations and sectors with INS and ISO 3166-2 codes, validity dates and source, used by INS, Interior and CKAN results: [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224). Its authority is decided first: [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125).
- Replace silent substring matching with code-based resolution, explicit match kinds and a no-false-merge policy; return ambiguity as typed candidates and record superseded identities: [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228). Automatic transliteration or probabilistic matching is not proposed.
- Close the normalisation gaps in `fold` (combining marks, non-breaking space, apostrophe variants, gaf decision) with failing-first tests, and write the policy: [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229).
- Parse only unambiguous numbers, caveat the rest, and carry dates, units and currency beside the verbatim value: [#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196), [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233).
- Expose portal-provided labels and units and held reference lists through schema tools and MCP resources, never inventing definitions: [#235](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/235).
- Preserve unmapped columns when a resource map projects to `Place`: [#343](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/343).
- Label language and script of returned text and decide the cross-language query policy: [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126).
- Standardise terminology by reference to external standards plus a reviewed crosswalk: [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123), [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123); inventory reference registries first: [#223](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/223); defer the bilingual institutional vocabulary: [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125).
- Entity types and cross-dataset links: geography first, then institutions; relationships as fields on results rather than a stored index: [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124).
- A localized fixture corpus and semantic-quality tests: [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232).

Trade-off: a gazetteer adds a maintained data asset with a drift risk, which is why its owner and refresh source must be decided before it is built.

## Decisions required and their owners

| Decision needed | Owner role | Questions | Tracked by |
| --- | --- | --- | --- |
| Canonical-model strategy: pass-through, thin shared reference layer, or full schema | Product Owner | [Q033](#q033), [Q035](#q035), [Q036](#q036) | [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122), [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) |
| Which entity types get shared identity and in what order | Product Owner | [Q041](#q041) | [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) |
| Language and script labelling of text fields, and cross-language query policy | Product Owner | [Q239](#q239), [Q242](#q242) | [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126) |
| How terminology, taxonomies and code lists are standardised across institutions | Data Steward | [Q037](#q037) | [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) |
| Whether to keep a reviewed crosswalk of institutional terminology differences | Data Steward | [Q039](#q039) | [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) |
| Authoritative, versioned source for administrative geography and reference registries | Data Steward | [Q243](#q243), [Q244](#q244) | [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) |
| Whether to ship a bilingual institutional, legal-form, procurement and budget vocabulary | Data Steward | [Q245](#q245) | [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) |
| Cross-dataset relationship model: fields on results or a persisted link index | Technical Lead | [Q042](#q042) | [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124) |
| Representation contract for periods, units, currency, language tags and normalisation policy | Technical Lead | [Q034](#q034), [Q240](#q240), [Q246](#q246) | [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196) |

Questions [Q038](#q038), [Q040](#q040) and [Q251](#q251) (owner: Technical Lead) and [Q043](#q043) and [Q241](#q241) (owner: Data Steward) are also undecided in the records, but they have no decision gap of their own: their open items are engineering or validation work tracked by [#235](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/235), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228) and [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232), and the geography items depend on the authority decision in [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125). Legal interpretation of identifiers (company, tax) needs qualified legal review ([Q244](#q244)).

## Validation plan

Tests that exist today (all recorded as passing in the central baseline run):

- `crates/tn-mcp-common/src/governorates.rs::a_name_matches_across_scripts_spellings_and_articles` and `crates/tn-mcp-common/src/governorates.rs::every_name_finds_its_own_governorate_and_no_other` for governorate matching.
- `crates/tn-mcp-common/src/text.rs::folding_is_idempotent` and `crates/tn-mcp-common/src/text.rs::arabic_letters_are_kept_and_only_their_variance_unified` for folding; `tests/conformance/tests/one_implementation.rs::accent_folding_has_one_implementation` guards against a second accent map.
- `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` and `crates/tn-html-crawl/src/divisions.rs::two_rows_that_key_alike_are_refused_rather_than_merged` for report-not-resolve behaviour.
- `crates/tn-tabular/src/table.rs::text_that_looks_numeric_still_reads_as_a_number` for decimal commas.
- `tests/conformance/tests/english_queries.rs::every_server_says_to_translate_an_english_query` for the model-side translation instruction.
- `crates/tn-ckan-client/src/models.rs::raw_fields_survive_round_tripping` for preserved raw fields.

Tests or measurements that do not exist yet: assertions for decomposed accents, non-breaking space, gaf, thousands-separated numbers, delegations, currency and timezone ([Q251](#q251)); a must-not-match set for place matching (for example Tunisie versus Tunis); property tests for `fold` ([TD-069](tech-debt-register.md#td-069)); a cross-language recall and precision measurement ([Q242](#q242)); a test that gazetteer codes agree with the INS region fixture. Each proposed change should add its failing test first.

Reviews and sign-offs needed: Data Steward review of the gazetteer source and the 264 versus 274 delegation counts; Product Owner approval of the model strategy; a qualified Arabic-language reviewer for any bilingual vocabulary (none is named today, [Q245](#q245)); Legal Counsel review before any identifier or registry data is adopted.

## Cross-references

- [Q044](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044) to [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048): quality dimensions, missing values and validation behaviour belong to category 5; this category only supplies parsing and representation.
- [Q053](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q053) to [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056): temporal meaning, history and freshness belong to category 5.
- [Q247](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247): legal terms governing reuse of reference data and identifiers belong to category 5.
- [Q060](06-data-representation-query-model-and-analytical-execution.md#q060), [Q061](06-data-representation-query-model-and-analytical-execution.md#q061), [Q065](06-data-representation-query-model-and-analytical-execution.md#q065), [Q072](06-data-representation-query-model-and-analytical-execution.md#q072): representations, indexes, operations and engine choice, including joins across datasets, belong to category 6.
- [Q078](07-workflow-orchestration-results-and-failure-semantics.md#q078): whether results are inline or exposed as resources belongs to category 7, and relates to [Q038](#q038).
- [Q091](08-mcp-protocol-client-interoperability-and-developer-experience.md#q091), [Q093](08-mcp-protocol-client-interoperability-and-developer-experience.md#q093): client capability differences and discovery of coverage belong to category 8.
- [Q021](03-source-integration-and-data-acquisition.md#q021), [Q030](03-source-integration-and-data-acquisition.md#q030): source inventory and source-specific adapters (parsing of the source formats) belong to category 3.

## Status of the questions in this category

Decision status:

| Scope | Questions | `DECIDED` | `UNDECIDED` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 20 | 0 | 20 | 0 | 0 |
| 4.1 Canonical representation | 4 | 0 | 4 | 0 | 0 |
| 4.2 Shared semantics and terminology | 3 | 0 | 3 | 0 | 0 |
| 4.3 Entity resolution and cross-dataset relationships | 4 | 0 | 4 | 0 | 0 |
| Tunisia-specific supplement | 9 | 0 | 9 | 0 | 0 |

Implementation status:

| Scope | Questions | `IMPLEMENTED` | `PARTIAL` | `NOT_IMPLEMENTED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 20 | 0 | 14 | 6 | 0 |
| 4.1 Canonical representation | 4 | 0 | 3 | 1 | 0 |
| 4.2 Shared semantics and terminology | 3 | 0 | 2 | 1 | 0 |
| 4.3 Entity resolution and cross-dataset relationships | 4 | 0 | 2 | 2 | 0 |
| Tunisia-specific supplement | 9 | 0 | 7 | 2 | 0 |

Evidence status:

| Scope | Questions | `TEST_VERIFIED` | `CODE_VERIFIED` | `DOCUMENTED_ONLY` | `INSUFFICIENT` | `CONFLICTING` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 20 | 5 | 15 | 0 | 0 | 0 | 0 |
| 4.1 Canonical representation | 4 | 0 | 4 | 0 | 0 | 0 | 0 |
| 4.2 Shared semantics and terminology | 3 | 0 | 3 | 0 | 0 | 0 | 0 |
| 4.3 Entity resolution and cross-dataset relationships | 4 | 0 | 4 | 0 | 0 | 0 | 0 |
| Tunisia-specific supplement | 9 | 5 | 4 | 0 | 0 | 0 | 0 |

Investigation class:

| Scope | Questions | `CODE_VERIFIABLE` | `EXTERNALLY_VERIFIABLE` | `HUMAN_DECISION_REQUIRED` | `NOT_APPLICABLE` |
|---|---:|---:|---:|---:|---:|
| All | 20 | 4 | 2 | 14 | 0 |
| 4.1 Canonical representation | 4 | 0 | 0 | 4 | 0 |
| 4.2 Shared semantics and terminology | 3 | 1 | 0 | 2 | 0 |
| 4.3 Entity resolution and cross-dataset relationships | 4 | 0 | 0 | 4 | 0 |
| Tunisia-specific supplement | 9 | 3 | 2 | 4 | 0 |

## Answer records

## 4.1 Canonical representation

<a id="q033"></a>

### Q033 — What canonical data model will represent datasets from heterogeneous institutions while preserving source-specific fields and meanings?

| Field | Value |
|---|---|
| Subcategory | 4.1 Canonical representation |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document states a canonical-model decision (CONTRIBUTING only forbids inventing schema fields), so UNDECIDED; a repo-wide grep finds no canonical schema, so NOT_IMPLEMENTED and CODE_VERIFIED by absence; resolving it needs an accountable product/technical owner choice.

**Current state (fact).**

No canonical cross-source data model exists. Each source family keeps its own shapes and the server returns them with light cleaning: CKAN packages keep unknown fields in a flattened `extra` map (`crates/tn-ckan-client/src/models.rs:183-187`), DataStore column ids are returned verbatim (`models.rs:359-371`), INS observations carry the portal's attribution, unit and raw text, and Interior/Environment data are returned as parsed tables. What is shared across sources is the response vocabulary (the `ResultEnvelope`, six caveats, nine error kinds, `DocumentId{portal,kind,key}`), not content. Two small exceptions exist: `Place` (name, latitude, longitude, venue, category, source_dataset) for culture and transport places (`crates/tn-ckan-server/src/places.rs:163-185`), populated through pinned TOML resource maps (`crates/tn-ckan-server/resources/transport.toml:40-70`), and the 24-entry `Governorate` table (`crates/tn-mcp-common/src/governorates.rs:19-33`). `Place` drops every column not mapped. Source-specific meaning is preserved mostly by not transforming: names, units and column ids are passed as sent. Documents state the rules 'never invent schema fields' and 'portal quirks do not go in shared crates' (`CONTRIBUTING.md:28-45`) and the data.gov.tn spec requires raw CKAN fields to be preserved with normalised structs only where a schema is stable (`docs/02-server-specs/MCP-01-data-gov-tn.md:170-171`), but these are per-source rules: no document sets a cross-source target model.

**Evidence.**

- absence — `grep -rniE 'canonical (model|schema)|unified (model|schema)|common schema' --include=*.rs crates servers` — 0 matches: no code names a canonical, unified or common cross-source schema.
- doc — `CONTRIBUTING.md:28-45` — Hard rules: never invent endpoints, resource ids or schema fields; portal quirks stay out of shared crates unless proven permanent. Nothing here addresses a canonical model.
- code — `crates/tn-ckan-server/src/places.rs:163-185` — Place is the only small shared content shape: name, latitude, longitude, venue, category, distance and source_dataset; other source columns are not carried.
- code — `crates/tn-ckan-server/resources/transport.toml:40-70` — Pinned resource map: per-resource columns table maps source column names (for example 'Non de station') onto name/latitude/longitude/venue/category.
- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — Governorate carries four name fields only (french, arabic, also, published); no code, no validity period, no source citation.
- code — `crates/tn-ckan-client/src/models.rs:183-187` — Package keeps every field the portal sent that the type does not model in a flattened serde `extra` map instead of discarding it.
- code — `crates/tn-mcp-common/src/id.rs:78-100` — DocumentKind has four kinds (Dataset, Resource, Sheet, Cube): an addressing scheme for the search/fetch pair, not a content model.
- test — `crates/tn-ckan-client/src/models.rs::raw_fields_survive_round_tripping` — Passed in test_all.log: fields the Package type does not model are still reachable in `extra` after deserialising a data.gov.tn fixture.
- doc — `docs/02-server-specs/MCP-01-data-gov-tn.md:170-171` — Spec 'Field normalization rule': the MCP must preserve raw CKAN fields in generic responses and expose normalised higher-level structs only where the schema is stable and known. A per-source rule, not a cross-source canonical model.

**Assessment.**

Fact: pass-through preserves source meaning, which is the safest default for specialist users, and the code avoids guessing (governorate() returns None rather than a near match). Fact: the cost is that callers receive heterogeneous shapes (dates, units, name columns differ per source) and must interpret each; there is no queryable cross-source layer. Inference: because the project is an MCP tool surface for an LLM client, a heavy canonical schema may be unnecessary; a thin shared layer (places, periods, units, administrative codes) is the likelier fit, but this is a product choice, not something the code can settle. Risk: without a recorded decision, per-source features keep adding private shapes (Place, Divisions, INS Attribution), making a later unification costlier.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: have the Product Owner and Technical Lead choose between (a) verbatim pass-through plus a thin shared reference layer (geography codes, period and unit representation, licence and language tags), (b) a canonical entity schema with per-source mapping files extending the resource-map workflow, or (c) status quo. Recommendation is (a) first, because it builds on existing Place/Governorate assets, keeps raw fields visible and needs no new storage. Trade-off: (a) does not enable cross-dataset queries beyond the shared references. Dependencies: Q034 representation choices, TOOL-24 in #82.

**Validation.** A recorded decision in docs/01-program/ARCHITECTURE.md; for the chosen option, a conformance or unit test that every tool in the golden surface returns the shared fields it promises.

**Related questions.** [Q034](#q034), [Q035](#q035), [Q036](#q036), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060), [Q239](#q239)

**GitHub work.**

- [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q034"></a>

### Q034 — How will the model represent identifiers, names, addresses, administrative hierarchies, geographic coordinates, dates, reporting periods, currencies, units, languages, and multilingual labels?

| Field | Value |
|---|---|
| Subcategory | 4.1 Canonical representation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** Only a per-field documented practice (units verbatim) exists, not a decision covering the listed concepts, so UNDECIDED; some concepts are handled (governorate names, coordinates, text folding) and others absent, so PARTIAL; verified by reading code and absence greps.

**Current state (fact).**

The code represents each concept differently or not at all. Identifiers: per-source (CKAN slug and UUID, INS cube/dimension/element keys, Interior slug); no cross-source id. Names and multilingual labels: portal text kept as sent, Arabic held in flat sibling fields (`title_ar`, `notes_ar`, `crates/tn-ckan-client/src/models.rs:108-123`); `fold` is for comparison only (`crates/tn-mcp-common/src/text.rs:138-176`); no transliteration, translation or language tag. Administrative hierarchy: three unlinked representations (governorate table, Interior division join, INS region tree); no code or validity period (`crates/tn-mcp-common/src/governorates.rs:19-33`). Coordinates: decimal degrees as `f64` after comma-to-point replacement, or parsed from degrees-minutes-seconds text (`crates/tn-ckan-server/src/places.rs:248-263`); a Tunisia bounding box drops outliers (`crates/tn-ckan-server/src/places.rs:340-366`). Dates and periods: passed as the portal's strings; INS period prefix `YEARS` is the only one observed (`crates/tn-ins-client/src/observations.rs:78-84`); spreadsheet floats stay floats and spreadsheet date cells are rendered to text (`crates/tn-tabular/src/parse.rs:565-578`). Units: verbatim, default text `unknown` (`crates/tn-ckan-server/src/climate.rs:345-360`). Currency: no code handles currency (grep, absence evidence). Addresses: Interior and transport `venue`/`Commune` text only.

**Evidence.**

- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — Governorate carries four name fields only (french, arabic, also, published); no code, no validity period, no source citation.
- code — `crates/tn-ckan-server/src/places.rs:340-366` — Coordinates parsed to f64; rows outside 29-38.5N / 6-12.5E are dropped (debug log only).
- code — `crates/tn-ckan-server/src/climate.rs:335-365` — Climate row: date kept as text, unit verbatim or 'unknown', value parsed with comma replaced by point.
- code — `crates/tn-ins-client/src/observations.rs:78-84` — INS period frequency: only YEARS observed; other prefixes preserved verbatim.
- code — `crates/tn-mcp-common/src/text.rs:138-176` — fold: comparison-only normalisation of French accents and Arabic letter variants and digits; display text is not changed.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-135` — Records that climate units disagree (degC vs degc, hPa vs mm/j) and states units are returned verbatim, 'not normalised: picking one would hide an upstream data error behind a tidy answer'.
- absence — `grep -rniE '\b(TND|dinars?|millimes?|currency|iso ?4217)\b' crates servers --include=*.rs` — 0 matches: no currency representation in code.
- absence — `grep -rniE 'unit conversion|convert_unit|to_si|normalise_unit|normalize_unit' crates servers --include=*.rs` — 0 matches: no unit conversion or normalisation.
- external — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — INS publishes an official code system for governorates, delegations and sectors that could serve as the identifier basis (read from the source PDF; only the French half was legible).
- code — `crates/tn-ckan-server/src/places.rs:248-263` — coordinate(): numbers taken as-is; strings parsed as decimal after replacing comma with point, otherwise as DMS.
- code — `crates/tn-tabular/src/parse.rs:565-578` — XLSX cells: Int and Float kept as numbers, DateTime rendered to text, ISO date strings kept as text; no period type.

**Assessment.**

Fact: preserving values as sent avoids silent errors but pushes interpretation to the client. Risk seen in fixture data while reading the reference sources for this audit (not re-verified by the verifier): real sources mix DD/MM/YYYY with time, ISO dates, French and Arabic month names, space-separated thousands and comma decimals ('4 069 681', '47,5'), and currency labels 'Dt', 'DT', 'millime'; the number parser would fail or misread thousands separators (inference from code: `replace(',', ".")` then parse). A spreadsheet year can serialise as `2011.0`. Tunisian time is fixed UTC+1; the code has no time-zone handling, and CKAN timestamps are naive strings. Limitation: no live data was reachable, so behaviour on current portal data is not established.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define a minimal representation contract per concept and add it incrementally: administrative unit = code + names in fr/ar + source + validity; coordinates = WGS84 decimal degrees with the source column named; period = ISO 8601 interval plus the source string; currency = ISO 4217 TND with a decimal-scale note (millime); unit = source text plus an optional normalised code, never replacing the source; language = BCP 47 tag on bilingual fields. Alternatives: leave to clients and document only. Trade-off: normalisation can hide upstream errors (the climate unit case), so keep the verbatim value beside the normalised one.

**Validation.** A fixture-driven test per concept using the real formats (INS DD/MM/YYYY timestamps, comma decimals, 'Dt'/'DT') asserting normalised plus verbatim output; a review of the contract by a Data Steward.

**External sources.**

- INS Classification nationale des unites administratives (Code geographique tunisien 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11

**Related questions.** [Q033](#q033), [Q035](#q035), [Q038](#q038), [Q039](#q039), [Q043](#q043), [Q240](#q240), [Q246](#q246)

**GitHub work.**

- [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233) Periods, units, currency and language tags returned as normalised companions beside verbatim source values — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)
- [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224) Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q035"></a>

### Q035 — How will source-specific schemas map to canonical entities and attributes without losing information needed by specialist users?

| Field | Value |
|---|---|
| Subcategory | 4.1 Canonical representation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** A workflow document governs only the pinned CKAN place maps, not canonical entities, so no authoritative decision on source-to-canonical mapping (UNDECIDED); mapping exists for a few place collections only (PARTIAL); verified by reading the mapping code and TOML. Investigation class changed to HUMAN_DECISION_REQUIRED by the verifier: how sources map to canonical entities cannot be resolved until the canonical-model strategy (Decision gap shared with Q033) is chosen.

**Current state (fact).**

Source-to-shared mapping exists in one narrow area. Pinned TOML resource maps for the culture and transport portals name, per resource, which source columns hold name, latitude, longitude, venue and category (`crates/tn-ckan-server/resources/transport.toml:40-70`), following `docs/03-build-playbook/RESOURCE-MAP-WORKFLOW.md:26-30` (never guess field names; keep raw and normalised names visible; fail clearly when a resource disappears). The result is `Place`, which keeps name, coordinates, venue, category and the source dataset but discards every other column of the row (`crates/tn-ckan-server/src/places.rs:163-185`, `:340-366`). Rows with blank or out-of-bounds coordinates are dropped. Everywhere else there is no mapping: `get_resource_schema` returns column name and declared type only (`crates/tn-ckan-server/src/server.rs:1600-1609`), `read_tabular_resource` returns the parsed table, and climate rows are read via four required column names (`crates/tn-ckan-server/src/climate.rs:97`). Specialist users can always reach the full row through the tabular tools, so no information is lost on those paths; on the place tools it is lost by design. Two per-source spec rules govern mapping today: keep raw CKAN fields and normalise only where the schema is stable (`docs/02-server-specs/MCP-01-data-gov-tn.md:170-171`), and keep a validated resource-mapping file where raw field names vary (`docs/02-server-specs/MCP-02-agridata-tn-2.md:188-189`); neither defines canonical cross-source entities.

**Evidence.**

- code — `crates/tn-ckan-server/resources/transport.toml:40-70` — Pinned resource map: per-resource columns table maps source column names (for example 'Non de station') onto name/latitude/longitude/venue/category.
- code — `crates/tn-ckan-server/src/places.rs:163-185` — Place is the only small shared content shape: name, latitude, longitude, venue, category, distance and source_dataset; other source columns are not carried.
- doc — `docs/03-build-playbook/RESOURCE-MAP-WORKFLOW.md:15-30` — States the mapping rules: never guess field names, keep raw and normalised names visible, fail clearly, keep the map small.
- code — `crates/tn-ckan-server/src/server.rs:1600-1609` — SchemaField exposes only the column name and CKAN's declared type.
- code — `crates/tn-ckan-server/src/climate.rs:95-100` — Climate requires four fixed columns (Date, nom_fr, unite, valeur) rather than a mapping file.
- absence — `grep -rniE 'canonical (model|schema)|unified (model|schema)|common schema' --include=*.rs crates servers` — 0 matches: no code names a canonical, unified or common cross-source schema.
- doc — `docs/02-server-specs/MCP-01-data-gov-tn.md:170-171` — Spec 'Field normalization rule': the MCP must preserve raw CKAN fields in generic responses and expose normalised higher-level structs only where the schema is stable and known. A per-source rule, not a cross-source canonical model.
- doc — `docs/02-server-specs/MCP-02-agridata-tn-2.md:188-189` — Spec 'Mapping rule': raw field names vary by resource, so a resources.toml mapping file must be maintained and validated at startup.

**Assessment.**

Fact: the mapping approach is safe (explicit, dated, fails loudly) but is per-resource hand curation; every new portal resource needs a new entry and surveys show schemas rarely agree ('no two agree on a schema', transport.toml header). Fact: Place cannot carry extra attributes such as opening hours, so a specialist needing them must use the tabular tools and know the column names. Inference: because there is no canonical target besides Place, 'canonical mapping' effectively means 'resource map for places'; scaling it to other entity types needs the Q033 decision first.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the resource-map workflow as the mapping mechanism and extend it only after Q033 is decided; add an optional `extra` passthrough on Place (raw row subset, verbatim) so mapped results do not discard source attributes. Alternative: expose the mapping file as an MCP resource so clients can see which source column became which field. Trade-off: passthrough enlarges responses (the 1 MiB response check applies).

**Validation.** A unit test over a fixture resource asserting that a mapped place keeps its unmapped columns in the passthrough; review of mapping files against the dated schema survey.

**Related questions.** [Q033](#q033), [Q036](#q036), [Q038](#q038), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060)

**GitHub work.**

- [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#343](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/343) Place results keep the source columns their resource map does not project, or name the tool that returns them — Engineering P3 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q036"></a>

### Q036 — How will the architecture distinguish a dataset, a table, a record, an entity, an attribute, a measure, a dimension, and a derived indicator?

| Field | Value |
|---|---|
| Subcategory | 4.1 Canonical representation |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document defines these concepts as a model (UNDECIDED); the code distinguishes dataset, resource/table and cube concretely but has no entity, attribute, measure, dimension or derived-indicator abstraction beyond INS (PARTIAL); verified by reading the id and INS code.

**Current state (fact).**

The distinctions that exist are source-technical, not conceptual. `DocumentKind` separates Dataset, Resource, Sheet and Cube for the `search`/`fetch` pair (`crates/tn-mcp-common/src/id.rs:78-100`), and a test-backed rule stops a resource id being resolved as its parent dataset. Dataset versus resource is the CKAN package/resource distinction (`crates/tn-ckan-client/src/models.rs`); table versus record is the parsed `Table` and its rows (`crates/tn-tabular/src/table.rs`), with column types inferred from data (`table.rs:215-260`). The INS client is the only place with measure/dimension semantics: cubes, dimensions, dimension elements (key, name, ISO, attribution) and indicator values that cannot be returned without a known, non-empty attribution line, otherwise the call fails (`crates/tn-ins-client/src/observations.rs:1150-1168`); the element `Attribution` carries optional sources, unit, methodology, comment and timestamp (`crates/tn-ins-client/src/elements.rs:39-54`). The search result type marks whether an element is `measurable` (`crates/tn-ins-client/src/elements.rs:214-228`). Entities (institution, place, company) and derived indicators are not modelled: climate observations are rows with a measurement name, unit and value, and no tool computes or labels derived indicators.

**Evidence.**

- code — `crates/tn-mcp-common/src/id.rs:78-100` — DocumentKind: Dataset, Resource, Sheet, Cube.
- code — `crates/tn-tabular/src/table.rs:215-260` — Column type inferred from cell values (integer, number, boolean, text), not from a declared schema.
- code — `crates/tn-ins-client/src/observations.rs:1150-1168` — An INS value cannot be returned unless its indicator has a known attribution whose line is non-empty; the check does not require sources, unit or methodology individually.
- code — `crates/tn-ins-client/src/elements.rs:214-228` — Match marks an element measurable (a leaf that plausibly carries numbers) and carries attribution; the dimension/measure distinction is heuristic.
- test — `crates/tn-ins-client/src/elements.rs::regions_parse_with_their_iso_codes` — Passed in test_all.log: the region dimension fixture parses and 'Gouvernorat de Tunis' carries ISO code TN-11 (checks the ISO attribute only).
- absence — `grep -rniE 'canonical (model|schema)|unified (model|schema)|common schema' --include=*.rs crates servers` — 0 matches: no code names a canonical, unified or common cross-source schema.
- code — `crates/tn-ins-client/src/elements.rs:39-54` — Attribution: sources, unit, methodology, comment, timestamp, all Option<String>.

**Assessment.**

Fact: the INS path respects a measure/dimension/attribution structure because the source API does; CKAN and crawled sources have no such structure and are tables of text. Inference: 'measurable' is a heuristic and a measure/dimension split for CKAN tables would require inference from column names, which the CONTRIBUTING rule against inventing schema fields discourages. Derived indicators are absent, which is consistent with the read-only retrieval scope but means users cannot tell computed from published figures if one is ever added.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: define a short glossary of the eight terms in the architecture docs, mapped to what each source supplies today (for example 'measure' only where the source declares it), and mark derived indicators as out of scope unless an owner adds them with explicit labelling. Alternative: no glossary, rely on source terms. Trade-off: a glossary without enforcement can drift; tie it to the golden tool surface.

**Validation.** A glossary in docs/01-program/ARCHITECTURE.md reviewed by the owner; a documentation test that every tool description uses glossary terms consistently.

**Related questions.** [Q033](#q033), [Q035](#q035), [Q037](#q037), [Q038](#q038)

**GitHub work.**

- [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

## 4.2 Shared semantics and terminology

<a id="q037"></a>

### Q037 — How will common concepts, field definitions, taxonomies, classifications, and business terms be standardized across government sources?

| Field | Value |
|---|---|
| Subcategory | 4.2 Shared semantics and terminology |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document sets a standardisation policy for concepts, taxonomies or code lists (UNDECIDED); no shared taxonomy or definition store exists in code, only the governorate table (NOT_IMPLEMENTED); verified by absence greps; standardising across institutions needs data-steward judgement.

**Current state (fact).**

Terminology is not standardised across sources. Each portal's categories, themes and vocabularies are returned in the portal's own words: the catalogue's `national_theme` is polluted with raw UUIDs and test data (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:97-100` area), climate measurement names come from two firmware families that share no vocabulary (eight stations report `Température`, five `HC Air temperature`), and INS indicator names are INS's. The one shared reference is the 24-row governorate table (`crates/tn-mcp-common/src/governorates.rs:64`) with its folding-based name matching, plus a table of 145 accented catalogue words used to expand search queries (`crates/tn-mcp-common/src/text.rs:381-527`), which is a spelling aid, not a taxonomy. No code list, thesaurus, SKOS/ontology or business-term store exists (grep below). The DCAT bulk interface is used only as a capability flag and a client method (`crates/tn-ckan-client/src/client.rs:475-520`), not to publish a vocabulary.

**Evidence.**

- absence — `grep -rniE 'skos|ontology|crosswalk|thesaurus|code ?list|codelist' --include=*.rs crates servers` — 0 matches: no taxonomy, code-list, thesaurus or ontology code.
- absence — `grep -rniE 'canonical (model|schema)|unified (model|schema)|common schema' --include=*.rs crates servers` — 0 matches: no code names a canonical, unified or common cross-source schema.
- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:97-135` — Documents unusable national_theme values and the two non-overlapping climate vocabularies; confirms heterogeneity is recorded, not resolved.
- code — `crates/tn-ckan-client/src/client.rs:475-520` — dcat_page fetches DCAT JSON pages from the national catalogue; no tool maps DCAT or any other vocabulary to a shared taxonomy.
- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — Governorate carries four name fields only (french, arabic, also, published); no code, no validity period, no source citation.

**Assessment.**

Fact: the repo records vocabulary heterogeneity but does not attempt to standardise it, which avoids inventing equivalences. Limitation: standardising terms across institutions is a data-stewardship task that needs the institutions' own definitions; an engineering team cannot supply them. Inference: the useful near-term standard is external (INS classifications, ISO codes, DCAT), adopted by reference rather than authored here.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: adopt existing external standards by reference where they exist (INS administrative classification, ISO 3166-2, ISO 4217, DCAT themes) and maintain a small reviewed glossary file of business terms with their source institution and definition link; do not author new national taxonomies. Alternative: leave to clients. Owner: Data Steward, with Legal Counsel consulted if terms carry legal meaning.

**Validation.** A reviewed glossary file with source and retrieval date for each term; a test that every term in tool output vocabularies maps to a glossary entry or is explicitly marked source-only.

**External sources.**

- INS Classification nationale des unites administratives (Code geographique tunisien 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11

**Related questions.** [Q033](#q033), [Q036](#q036), [Q038](#q038), [Q039](#q039), [Q244](#q244)

**GitHub work.**

- [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources — Decision P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q038"></a>

### Q038 — How will the MCP expose machine-readable definitions, units, allowed values, code lists, and semantic metadata so that clients interpret fields consistently?

| Field | Value |
|---|---|
| Subcategory | 4.2 Shared semantics and terminology |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document commits to exposing field semantics (UNDECIDED); tool output schemas, INS attribution and per-reading units exist but definitions, allowed values and code lists are not exposed and MCP resources are not offered (PARTIAL); verified by code and absence greps.

**Current state (fact).**

Machine-readable semantics are limited to structure. Tools publish JSON output schemas (test-verified for the Interior and Environment servers by `the_tool_catalog_is_sorted_with_output_schemas`, `crates/tn-html-crawl/src/interieur_server.rs:1779`), which describe field names and types and caveat vocabulary but not units or definitions. Per-source semantics reach the caller as follows: INS indicators carry an attribution (optional sources, unit, methodology, comment, timestamp) and a call fails if the attribution line is missing or empty (`crates/tn-ins-client/src/observations.rs:1150-1168`); climate readings carry the unit verbatim (`crates/tn-ckan-server/src/climate.rs:335-365`) and `list_climate_stations` lists every unit and measurement a station reports; `get_resource_schema` returns only column name and CKAN's declared type, which is often `text` for numeric data (`crates/tn-ckan-server/src/server.rs:1000-1046`, `:1600-1609`), and the DataStore field model has no description, unit or allowed-values attribute (`crates/tn-ckan-client/src/models.rs:359-371`). Allowed values appear only where a tool offers a filter vocabulary. MCP resources, prompts and completions are not declared: the server capabilities enable tools only (`crates/tn-mcp-common/src/identity.rs:96`).

**Evidence.**

- test — `crates/tn-html-crawl/src/interieur_server.rs::the_tool_catalog_is_sorted_with_output_schemas` — Passed: every Interior tool has an output schema.
- code — `crates/tn-ckan-client/src/models.rs:359-371` — DatastoreField holds only id and type; no description, unit or code list is read from the portal.
- code — `crates/tn-ckan-server/src/server.rs:1000-1046` — get_resource_schema builds fields from datastore_search with name and type only; a failure returns an empty list plus a partial_coverage caveat.
- code — `crates/tn-ins-client/src/observations.rs:1150-1168` — INS values require a known, non-empty attribution line; the unit and methodology inside it are optional fields.
- code — `crates/tn-ckan-server/src/climate.rs:335-365` — Climate unit passed per reading; default 'unknown'.
- absence — `grep -rnE 'enable_resources|enable_prompts|enable_completions' --include=*.rs crates servers` — 0 matches: no MCP resources, prompts or completions are declared; only tools.
- code — `crates/tn-mcp-common/src/identity.rs:96` — ServerCapabilities::builder().enable_tools().build(): only the tools capability is advertised.

**Assessment.**

Fact: the strongest semantic metadata is INS attribution and per-reading units, which are source-supplied; the weakest is CKAN column metadata where the declared type is unreliable (agridata types every value as text). Inference: CKAN DataStore can carry field `info` (labels, notes) on some portals, but the code does not read it, so any such definitions are lost; whether the four portals populate it is not established. A machine-readable definitions endpoint would need data from the institutions (Q037).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) surface any field-level label, unit or notes the portal provides in `get_resource_schema` (verbatim, with the source stated); (2) expose reference lists the server already holds (governorate names, climate measurement and unit vocabulary, pinned resource maps) as read-only MCP resources, aligning with the open #82 item on resources; (3) never invent definitions. Alternative: put definitions only in tool descriptions. Trade-off: portal-sourced text is untrusted and must pass the sanitiser.

**Validation.** A test over a recorded DataStore fixture with field info asserting it appears in get_resource_schema; a conformance test that declared resources list and read successfully.

**Related questions.** [Q034](#q034), [Q035](#q035), [Q037](#q037), [Q039](#q039), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060)

**GitHub work.**

- [#235](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/235) Schema tools return portal field labels and units, and reference lists are readable as MCP resources — Engineering P2 — milestone [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7)

---

<a id="q039"></a>

### Q039 — How will differences in terminology between institutions be represented, mapped, and explained rather than silently treated as equivalent?

| Field | Value |
|---|---|
| Subcategory | 4.2 Shared semantics and terminology |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** A documented practice says disagreements are not normalised (units), but there is no decision on representing terminology differences generally (UNDECIDED); the code avoids equating terms in several places and reports disagreements in the division join but has no mapping or explanation layer (PARTIAL).

**Current state (fact).**

The code does not silently equate differing terms in the cases it handles, and it has no structure for explaining them. Examples: `list_climate_stations` returns every unit a station reports for a measurement instead of picking one (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-126` records the reason: choosing would hide an upstream data error); the division join reports the 264 versus 274 delegation disagreement across 8 governorates rather than choosing (`crates/tn-html-crawl/src/divisions.rs:288-330`, test `the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates`); two rows that fold to the same key are refused rather than merged (`two_rows_that_key_alike_are_refused_rather_than_merged`). `same_place` treats names as the same place when both resolve to one governorate, otherwise falls back to folded substring containment (`crates/tn-mcp-common/src/governorates.rs:144-153`), which is an equivalence the code does assert. Different institutions' words for similar concepts (for example the two firmware vocabularies for temperature) are not mapped or flagged as related.

**Evidence.**

- doc — `docs/04-ops-reference/KNOWN-LIMITATIONS.md:113-135` — Records that climate units disagree (degC vs degc, hPa vs mm/j) and states units are returned verbatim, 'not normalised: picking one would hide an upstream data error behind a tidy answer'.
- code — `crates/tn-html-crawl/src/divisions.rs:288-330` — The only cross-dataset join in the code: four Interior datasets joined by governorate name with a 'spine' dataset deciding the order.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed: the join reports 264 listed versus 274 counted delegations and 8 disagreements rather than choosing one.
- test — `crates/tn-html-crawl/src/divisions.rs::two_rows_that_key_alike_are_refused_rather_than_merged` — Passed: rows with colliding keys are refused rather than merged.
- code — `crates/tn-mcp-common/src/governorates.rs:125-153` — governorate() returns None for anything that is not one of 24 governorates (never a guess); same_place() falls back to folded substring containment otherwise.
- absence — `grep -rniE 'skos|ontology|crosswalk|thesaurus' --include=*.rs crates servers` — 0 matches: no mapping or explanation structure for terminology differences.

**Assessment.**

Fact: the stance 'report the disagreement, do not choose' is applied consistently where it was found to matter, and is backed by tests. Risk: `same_place` substring fallback can equate a delegation or city name with any text containing it (inference from the code; not run). Research on reference data suggests the 264 versus 274 gap may reflect two vintages rather than portal inconsistency, but the creation decrees were not found, so which is legally current is unverified and needs qualified review; this audit makes no legal conclusion. No facility exists to say that two terms are related but not equivalent.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: adopt the rule 'never equate, always map explicitly': a reviewed crosswalk file with relation types (exact, broader, narrower, related, not-equivalent), source institutions and evidence link, surfaced in results as a caveat when two sources are shown together. Restrict `same_place` substring fallback to an explicit fuzzy mode. Alternatives: keep per-case handling. Owner: Data Steward; Legal Counsel for terms with legal effect.

**Validation.** A crosswalk fixture with at least the climate temperature vocabularies and the delegation vintages, and tests asserting relation types appear in results; sign-off by the Data Steward.

**External sources.**

- INS Classification nationale des unites administratives (Code geographique tunisien 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11

**Related questions.** [Q037](#q037), [Q038](#q038), [Q043](#q043), [Q243](#q243)

**GitHub work.**

- [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources — Decision P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)
- [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228) Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)
- [#275](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/275) Coordinate column heuristics and the Tunisia bounding box are checked against real data and sourced — Investigation P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## 4.3 Entity resolution and cross-dataset relationships

<a id="q040"></a>

### Q040 — How will the system identify the same real-world entity when it appears under different names, identifiers, spellings, or formats across sources?

| Field | Value |
|---|---|
| Subcategory | 4.3 Entity resolution and cross-dataset relationships |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document decides an entity-resolution approach (UNDECIDED); only governorate-name matching, harvested-copy detection and a division join exist, no general resolution (PARTIAL); verified by absence greps and tracing those paths.

**Current state (fact).**

No general entity resolution exists (grep for linkage and similarity code returns 0). Three narrow mechanisms do: (1) `governorate(name)` resolves any French, Arabic or listed Latin spelling of a governorate to one of 24 entries and returns None otherwise (`crates/tn-mcp-common/src/governorates.rs:125-140`; test `every_name_finds_its_own_governorate_and_no_other`); (2) the Interior division join links four datasets by folded governorate name and refuses colliding keys (`crates/tn-html-crawl/src/divisions.rs:288-330`); (3) for the national catalogue, a harvested copy is recognised and its original publisher host is named in a caveat (`crates/tn-ckan-server/src/catalog.rs:1070-1080`), but harvested duplicates are not collapsed in the deep search, which merges by portal only. A CKAN slug can exist on two portals; the UUID plus portal prevents cross-resolution. INS region keys, Interior names and CKAN `spatial_geoName` values are not linked by any code. Cities, delegations and communes have no cross-script mapping. Normalisation gaps follow from the code: `fold` applies no Unicode normalisation and maps no gaf letter, and the matching key strips only ASCII space, hyphen, underscore, apostrophes and dots (`crates/tn-mcp-common/src/governorates.rs:108-120`), so a decomposed accent, an internal non-breaking space or a gaf spelling (for example of Gabès, listed only as `قابس`, `governorates.rs:83`) would not resolve (inference from code reading; not executed).

**Evidence.**

- absence — `grep -rniE 'record linkage|entity resolution|levenshtein|jaro|strsim|edit distance' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no entity-resolution or fuzzy-matching code or dependency in the workspace.
- code — `crates/tn-mcp-common/src/governorates.rs:125-153` — governorate() returns None for anything that is not one of 24 governorates (never a guess); same_place() falls back to folded substring containment otherwise.
- test — `crates/tn-mcp-common/src/governorates.rs::every_name_finds_its_own_governorate_and_no_other` — Passed in the baseline run: every listed name resolves to its own governorate and no key names two.
- code — `crates/tn-html-crawl/src/divisions.rs:288-330` — The only cross-dataset join in the code: four Interior datasets joined by governorate name with a 'spine' dataset deciding the order.
- code — `crates/tn-ckan-server/src/catalog.rs:375-388` — spatial_geoName filter is exact; the search sends an OR of the French, Arabic and published spellings produced from the governorate table.
- code — `crates/tn-ins-client/src/elements.rs:84-92` — INS elements carry an opaque numeric key and an optional ISO attribute; nothing maps them to the governorate table.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — M20 epic lists TOOL-24 (shared tn-geo gazetteer with codes, resolve_place) and TOOL-23 (cross-portal search collapsing harvested copies) as open, unstarted items; #68 item 26 asks whether a non-government source is acceptable for the geography spine.
- external — <https://assets.publishing.service.gov.uk/media/68b996eb11b4ded2da19fe35/Tunisia_toponymic_factfile.pdf> — UK PCGN toponymic factfile (2025): states the French-style Roman-script spellings found on official Tunisian mapping are used, that Arabic romanisation systems give different spellings, and lists ISO 3166-2:TN codes.
- code — `crates/tn-ckan-server/src/catalog.rs:1070-1080` — harvest_caveat: a harvested dataset carries a caveat naming where the original is; the record is not merged with the original.
- code — `crates/tn-mcp-common/src/governorates.rs:108-120` — key(): fold, then strip ' ', '-', '_', apostrophes and '.'; no Unicode normalisation or NBSP handling.
- code — `crates/tn-mcp-common/src/text.rs:138-176` — fold maps precomposed Latin accents and some Arabic letter variants; no NFC/NFD step and no mapping for the gaf letters.
- absence — `grep -c 'ڨ' crates/tn-mcp-common/src/governorates.rs` — 0: no gaf spelling in the governorate alias table.

**Assessment.**

Fact: the approach is conservative (exact table, explicit None, refuse collisions), which prevents false merges but leaves most cross-source identity unresolved. Inference from code reading (not executed in this audit): NFD input, an internal NBSP and the Tunisian gaf (ڨ) would fail to resolve, and no fixture contains them, so the gap is latent. Transliteration is a real issue: PCGN notes that Arabic romanisation systems yield spellings different from official French-style names, so resolution needs a curated alias table or authoritative codes, not edit distance.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: use authoritative codes as the identity key wherever a source provides them (INS code, ISO 3166-2 via the INS ISO attribute) and keep fuzzy matching out of the default path; for names, extend the alias table and add Unicode normalisation and gaf variants with tests; return ambiguous matches as a ranked candidate list, never a silent pick. Alternatives: a probabilistic matcher (more recall, risk of false merges in a government-data context). Merge with the geography reference work (TOOL-24, #82).

**Validation.** Tests that all 24 governorates resolve from French, Arabic and one Latin form to one code; negative tests for ambiguous names; fixture tests for NFD, NBSP and gaf inputs.

**External sources.**

- Tunisia toponymic factfile — UK PCGN, Crown Copyright 2025 — <https://assets.publishing.service.gov.uk/media/68b996eb11b4ded2da19fe35/Tunisia_toponymic_factfile.pdf> — retrieved 2026-12-12
- INS Classification nationale des unites administratives (Code geographique tunisien 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11

**Related questions.** [Q041](#q041), [Q042](#q042), [Q043](#q043), [Q240](#q240), [Q243](#q243), [Q244](#q244)

**GitHub work.**

- [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224) Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)
- [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229) Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q041"></a>

### Q041 — Which entity types need shared identity and relationship models, such as institutions, companies, suppliers, municipalities, regions, projects, contracts, budgets, and administrative decisions?

| Field | Value |
|---|---|
| Subcategory | 4.3 Entity resolution and cross-dataset relationships |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document selects which entity types need shared identity (UNDECIDED); only governorates have a shared reference, so no model for the listed types exists (NOT_IMPLEMENTED); needs an accountable product and data-steward prioritisation.

**Current state (fact).**

Of the entity types named in the question, only administrative units are partly represented: the governorate table (24 entries, names only), the Interior division join (governorates, delegations, imada counts) and the INS region tree. Institutions appear as CKAN organisation text and Interior/ministry names; no identifier. Companies, suppliers, contracts, budgets, projects and administrative decisions are absent: no source in the repository covers them, and a search of the code for company-register, tax-id, procurement or budget identifiers finds nothing. Owner-decision item 26 in #68 lists uncovered sources (Mizaniatouna budget data, idaraty/Arkam, BCT statistics, ISIE elections, INM climate, HDX COD-AB boundaries) as unverified recon candidates awaiting an owner priority, and #82 records high-value sources as uncovered. A grep of the code for tax-id, company-register, postal-code, procurement and gazette identifiers finds nothing.

**Evidence.**

- absence — `grep -rniE 'ISO ?3166|TN-[0-9]{2}|p-?code|COD-AB|matricule|\bRNE\b|registre national' crates servers --include=*.rs` — 1 match only (the TN-11 test assertion in the INS elements test); no company-register, tax-id, postal-code or boundary-code handling.
- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — Governorate carries four name fields only (french, arabic, also, published); no code, no validity period, no source citation.
- code — `crates/tn-html-crawl/src/divisions.rs:288-330` — The only cross-dataset join in the code: four Interior datasets joined by governorate name with a 'spine' dataset deciding the order.
- code — `crates/tn-ckan-client/src/models.rs:108-123` — Package model has organisation and title text; no institution identifier model.
- issue — [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82) — M20 epic lists TOOL-24 (shared tn-geo gazetteer with codes, resolve_place) and TOOL-23 (cross-portal search collapsing harvested copies) as open, unstarted items; #68 item 26 asks whether a non-government source is acceptable for the geography spine.
- absence — `grep -rniE 'matricule|identifiant fiscal|tax.?id|code postal|postal|siren|marchés publics|tuneps|procurement|budget code|JORT' crates servers --include=*.rs` — 0 matches: no tax, company-register, postal, procurement or gazette identifier handling.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decisions issue, item 26: which uncovered sources matter most (Mizaniatouna budget, idaraty/Arkam, BCT, ISIE, INM, HDX COD-AB) and whether a non-government source is acceptable for the geography spine; all recon candidates, unverified.

**Assessment.**

Fact: geography is the only entity class with data in scope today, and it is the class with the clearest authoritative code systems (INS CNUA, ISO 3166-2:TN), so it is the natural first shared identity. Inference: institutions (publishers) are the next candidate because every dataset has one, and harvested copies already need original-publisher resolution; companies, contracts and budgets depend on sources that are not yet integrated and on legal and licensing questions (personal and commercial data) outside this question. The prioritisation is a product decision.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL (in priority order): (1) administrative units with codes and validity periods; (2) publishing institutions with a stable id and the portals' organisation names as aliases; (3) defer companies, contracts, budgets, projects and decisions until a source is verified and its licence and personal-data position reviewed by Legal Counsel. Alternatives: no shared identity beyond geography. Trade-off: each added entity type adds a reference dataset to maintain.

**Validation.** A recorded prioritised list of entity types with the source and identifier for each; for the first two, reference files with source and retrieval dates.

**External sources.**

- INS Classification nationale des unites administratives (Code geographique tunisien 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11

**Related questions.** [Q040](#q040), [Q042](#q042), [Q043](#q043), [Q244](#q244), [Q245](#q245)

**GitHub work.**

- [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q042"></a>

### Q042 — How will relationships between records and entities be represented, validated, and queried across independent datasets?

| Field | Value |
|---|---|
| Subcategory | 4.3 Entity resolution and cross-dataset relationships |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document describes a relationship model (UNDECIDED); no cross-dataset relationship representation, validation or query exists beyond one hard-coded join (NOT_IMPLEMENTED); verified by absence greps and reading the join. Investigation class changed to HUMAN_DECISION_REQUIRED by the verifier: the record's gap is a Decision on the relationship model (result fields vs a persisted link index), which needs a technical owner.

**Current state (fact).**

There is no relationship model and no cross-dataset query. The server does not store records, joins or query across datasets: queries are forwarded to each portal (`datastore_search`, INS `GetData`), SQL pass-through is refused by a documented rule (`docs/01-program/COMPATIBILITY.md:387-390`) and no query engine is present (grep below). The one relationship the code builds is the hierarchy governorate to delegation to imada in `get_administrative_divisions`, assembled in memory from four Interior datasets keyed by governorate name, with an explicit 'spine' dataset and reporting of disagreements (`crates/tn-html-crawl/src/divisions.rs:288-330`; test-verified by `the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` and `a_source_that_joins_to_nothing_is_absent_rather_than_zero`). The deep `search` fans out to portals and concatenates results without linking datasets (`crates/tn-ckan-server/src/server.rs:1155-1175`). Provenance is attached to each answer, which supports citing relations but is not a relation. A harvested-copy caveat is a one-way note on one record, not a link.

**Evidence.**

- code — `crates/tn-html-crawl/src/divisions.rs:288-330` — The only cross-dataset join in the code: four Interior datasets joined by governorate name with a 'spine' dataset deciding the order.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed: the join reports 264 listed versus 274 counted delegations and 8 disagreements rather than choosing one.
- test — `crates/tn-html-crawl/src/divisions.rs::a_source_that_joins_to_nothing_is_absent_rather_than_zero` — Passed in test_all.log: a source that joins to no governorate is reported absent, not zero.
- absence — `grep -rniE 'query planner|query engine|datafusion|polars|sql parser|sqlparser' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no query engine for cross-dataset queries.
- absence — `grep -rniE 'record linkage|entity resolution|levenshtein|jaro|strsim|edit distance' --include=*.rs --include=Cargo.toml crates servers` — 0 matches: no entity-resolution or fuzzy-matching code or dependency in the workspace.
- code — `crates/tn-ckan-server/src/server.rs:1155-1175` — Deep search runs one job per portal and merges results; no relationship between datasets is computed.
- doc — `docs/01-program/COMPATIBILITY.md:387-390` — datastore_search_sql is never called: arbitrary SQL from a model is an injection surface; read_only.rs keeps it out of the code.

**Assessment.**

Fact: statelessness keeps the server simple and avoids copying portal data (consistent with the read-only scope). Limitation: users cannot ask 'which datasets cover governorate X across all sources' except through per-source tools and name matching. Risk if relationships are added later: a name-keyed join is brittle (the Interior source misspells Tataouine as 'Tatouine' and the code works around it, `divisions.rs:300-310`); relations should hang off codes, not names. Whether a persistent store is acceptable is an architecture decision outside this question (state and storage are covered elsewhere).

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: do not build a general relationship store. Instead define a small, explicit relation set expressed as fields on existing results (place code on every geographic row; publisher id and original-record link on harvested copies), validated by tests against fixtures, and queryable through existing filters (for example a place-code filter). Alternative: a federation layer with a persisted link index (more power, new state and refresh costs). Dependencies: geography reference and entity-type priorities (Q040, Q041).

**Validation.** Tests asserting that every geographic result carries the shared code and that a code filter returns consistent rows across INS, Interior and CKAN fixtures.

**Related questions.** [Q040](#q040), [Q041](#q041), [Q043](#q043), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060), [Q061](06-data-representation-query-model-and-analytical-execution.md#q061)

**GitHub work.**

- [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124) Decide how cross-dataset relationships are represented: fields on results or a persisted link index — Decision P3 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q043"></a>

### Q043 — How will ambiguous matches, conflicting identifiers, merged entities, and changes in entity identity over time be represented?

| Field | Value |
|---|---|
| Subcategory | 4.3 Entity resolution and cross-dataset relationships |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document decides how ambiguity or identity change is represented (UNDECIDED); ambiguity is handled by refusing or reporting in a few places but there is no representation of merged or changing identity (PARTIAL); verified by code and absence of validity fields.

**Current state (fact).**

Ambiguity is handled conservatively and locally. `governorate()` returns None rather than guessing (`crates/tn-mcp-common/src/governorates.rs:125-140`); colliding keys in the division join are refused (`two_rows_that_key_alike_are_refused_rather_than_merged`); conflicting counts are reported as `disagreements` with both figures and their source slugs (test `the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates`); INS cube search returns a 'not found' error with up to five suggestions rather than answering about a close match (`crates/tn-ins-client/src/catalogue.rs:143-169`). Conflicting identifiers across portals are not detected. Identity over time is not represented: `Governorate` has no validity period or version (`governorates.rs:19-33`), a grep of the table and division code for validity, supersession or effective-date fields returns 0 matches, and the INS dimension's `LastUpdated` value is exposed verbatim as `last_updated` in the cube summary (`crates/tn-ins-client/src/server.rs:98-110`, `:575-584`), which is an update time, not a validity period. Merged entities (for example harvested copies) are noted by a caveat naming the original host, not by a merged-id link.

**Evidence.**

- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — Governorate carries four name fields only (french, arabic, also, published); no code, no validity period, no source citation.
- code — `crates/tn-mcp-common/src/governorates.rs:125-153` — governorate() returns None for anything that is not one of 24 governorates (never a guess); same_place() falls back to folded substring containment otherwise.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed: the join reports 264 listed versus 274 counted delegations and 8 disagreements rather than choosing one.
- test — `crates/tn-html-crawl/src/divisions.rs::two_rows_that_key_alike_are_refused_rather_than_merged` — Passed: colliding keys are refused, not merged.
- code — `crates/tn-ins-client/src/catalogue.rs:143-169` — resolve_cube returns NotFound with up to five suggestions instead of a silent closest match.
- absence — `grep -rniE 'valid_from|valid_to|valid_until|effective_date|supersed' crates/tn-mcp-common/src/governorates.rs crates/tn-html-crawl/src/divisions.rs` — 0 matches: no validity period, version or supersession on administrative units.
- external — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — INS publishes the national classification of administrative units (code geographique 2012) with INS governorate codes 11-83; the PDF lists the 24 governorates, delegations and sectors.
- code — `crates/tn-ins-client/src/server.rs:98-110` — DimensionSummary exposes last_updated (when the portal last updated the dimension); no validity or supersession field.

**Assessment.**

Fact: refusing or reporting ambiguity avoids silent false merges, which fits the repository's stated failure mode ('confidently wrong data'). Gap: administrative units change (delegations created or renamed); research found two Interior datasets that differ in exactly 8 governorates and are consistent with different vintages, but the decrees were not located and which count is legally current is unverified, so a legal or official-gazette check is required before asserting either. Without validity periods and versions, time-aware questions cannot be answered or even flagged.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) add a vintage identifier and valid-from/valid-to to the geography reference, sourced from INS publications, with the source date shown on results; (2) represent an ambiguous match as an explicit result type listing candidates with the matching reason, never a pick; (3) record merged or superseded identities as `replaces`/`replaced_by` references in the reference file. Alternatives: single current snapshot with a stated date (simpler, cannot answer historical questions). Legal Counsel or the Data Steward should confirm the authoritative delegation list.

**Validation.** Tests with a fixture of two vintages asserting that both are returned with their dates and that an ambiguous input yields candidates; Data Steward sign-off that the reference vintage matches the INS publication.

**External sources.**

- INS Classification nationale des unites administratives (Code geographique tunisien 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11

**Related questions.** [Q039](#q039), [Q040](#q040), [Q041](#q041), [Q243](#q243), [Q244](#q244)

**GitHub work.**

- [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224) Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)
- [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228) Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

## Tunisia-specific supplement

<a id="q239"></a>

### Q239 — How will Arabic, French, and any other languages present in Tunisian government sources coexist in canonical values, labels, metadata, and query semantics while preserving the original source text?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No repository document or issue decides how Arabic and French coexist in values and queries (issue #68 item 28 on audience and languages is unticked), so UNDECIDED. The pass-through of source text and the cross-script governorate matching exist but there is no model, so PARTIAL; verified by reading the code. Settling it needs a product owner.

**Current state (fact).**

Source text is preserved by not transforming it: portal strings are returned as published after safety sanitising, and `fold` is documented as 'for comparison only — never for display' (`crates/tn-mcp-common/src/text.rs:72-76`). Arabic and French live side by side as flat sibling fields from the source: `title`/`title_ar` and `notes`/`notes_ar` on CKAN packages (`crates/tn-ckan-client/src/models.rs:116-122`, returned unchanged apart from sanitising at `crates/tn-ckan-server/src/server.rs:918-926`), and as bilingual column pairs such as `Label_fr`/`Label_ar` (`fixtures/ckan/transport_datastore_schemas.json:937-952`) and `nom_ar,nom_fr,unite` (`fixtures/csv/agridata_sample.csv:1`). The Interior portal is crawled in both locales (`crates/tn-html-crawl/src/interieur_server.rs:633-650`) and, when the query contains Arabic script, its Arabic titles are exposed as `title_ar` (`crates/tn-html-crawl/src/interieur_server.rs:220-226`, script check at `:1366-1369`). Query handling is: fold both sides (accents, Arabic letter variants) for in-memory matches, and for the 24 governorates a hand-written table maps French, Arabic and Latin spellings to one entity (`crates/tn-mcp-common/src/governorates.rs:64-89`). There is no canonical multilingual value model: no language tag on any field, no per-value `lang`/`script` metadata in responses (the only script check is the Interior server's Arabic-query routing), no canonical label per entity beyond the 24-row table. The servers tell the calling model to translate English queries into French or Arabic (`crates/tn-ckan-server/src/server.rs:37-40`), held by a conformance test.

**Evidence.**

- code — `crates/tn-mcp-common/src/text.rs:72-76` — fold output is documented as comparison-only; published text is not rewritten.
- code — `crates/tn-ckan-client/src/models.rs:116-122` — Arabic is carried as flat sibling fields title_ar and notes_ar, not as language-tagged values.
- code — `crates/tn-ckan-server/src/server.rs:918-926` — title_ar and notes_ar are returned as published (sanitised only).
- code — `crates/tn-mcp-common/src/governorates.rs:64-89` — The only cross-language entity table: 24 governorates with French, Arabic, published and Latin spellings.
- code — `fixtures/ckan/transport_datastore_schemas.json:937-952` — Real bilingual row pair Label_fr 'ARIANA' / Label_ar 'أريانة' in a recorded DataStore schema.
- code — `fixtures/ckan/data-gov-tn/package_search_rows1.json:1` — In the recorded national-catalogue record the title_ar and notes_ar values hold the same French text as title and notes (checked with a Python script), so a field name does not guarantee its language.
- test — `tests/conformance/tests/english_queries.rs::every_server_says_to_translate_an_english_query` — Passed in test_all.log: each server's instructions tell the model to translate an English query into French or Arabic.
- absence — `grep -rniE 'whatlang|lingua|lang_detect|language_tag|"lang"' --include=*.rs crates servers` — No language-tagging library or per-value lang field. Counter-example found with a broader search (grep -rn 'fn is_arabic' crates): the Interior server has a script test (any char in U+0600-06FF) that routes Arabic queries to the Arabic listing; that is script detection, not language tagging of returned values.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Owner-decision item 28 'Audience and languages (M19)' is unticked: who is the primary reader, French first then Arabic then English, who reviews the Arabic.
- code — `crates/tn-html-crawl/src/interieur_server.rs:220-226` — Interior search results carry a French `title` and an optional `title_ar`, given when the query was Arabic.
- code — `crates/tn-html-crawl/src/interieur_server.rs:1366-1369` — is_arabic: a query containing any U+0600-06FF character is treated as Arabic (script check, not language detection).

**Assessment.**

Fact: the design is 'preserve the source, fold for matching', which keeps source text intact and is the right default for a read-only gateway. Gaps (inference): there is no statement of which language is canonical for a value, no field says which language or script a returned string is in, and `title_ar` can hold French (recorded fixture), so a consumer that trusts the suffix is misled. Cross-language matching works only for the 24 governorates; every other entity relies on folded substring comparison inside one script. Because the model is left to translate queries, behaviour depends on the calling model rather than on tested server logic. No measurement exists of how often Arabic and French values for the same entity are both present.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: adopt and write down a 'source-text-preserved, additive-metadata' policy: never alter the published string; add optional metadata (detected script, declared language, source field) to returned text fields and list governorates and later other registry entities with a `names: {fr, ar, variants}` object. Alternatives: a full canonical multilingual schema (heavy, needs registries first, see Q243-Q245) or leave as is (cheapest, but leaves the mislabelled `_ar` fields). Trade-off: metadata adds response size and a maintenance duty. Depends on the audience decision (#68 item 28).

**Validation.** Owner sign-off recorded in an ADR; a conformance test asserting that every returned text field either carries a script label or is documented as unlabelled; fixture-based test that a record whose `title_ar` is Latin is flagged.

**Related questions.** [Q240](#q240), [Q242](#q242), [Q245](#q245), [Q251](#q251), [Q252](12-performance-architecture.md#q252)

**GitHub work.**

- [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126) Decide language and script labelling of returned text and the cross-language query policy — Decision P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q240"></a>

### Q240 — Which language-specific normalization rules are required for Arabic and French—including Unicode normalization, Arabic letter variants, diacritics, punctuation, whitespace, ligatures, accents, and apostrophes—and how will raw source values be preserved alongside normalized search representations?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document sets a normalisation rule list, so UNDECIDED. The `fold` function implements accent, ligature, Arabic variant and digit rules (tested), but Unicode normalisation forms, apostrophes, NBSP and the Tunisian gaf are missing, so PARTIAL. Named passing tests show the implemented rules; the gaps were shown by a probe I ran, so evidence is TEST_VERIFIED for the implemented part.

**Current state (fact).**

One shared function, `tn_mcp_common::fold` (`crates/tn-mcp-common/src/text.rs:138-176`), is the only normaliser; a conformance test fails if a second accent map appears (`tests/conformance/tests/one_implementation.rs::accent_folding_has_one_implementation`). It trims, lowercases, maps French accented vowels, `ç`, `ñ` and two CP850 mojibake bytes to ASCII, expands `œ`/`æ`, drops Arabic vowel marks U+064B-065F, superscript alef and tatweel, unifies `أ إ آ ٱ`->`ا`, `ة`->`ه`, `ى ئ ی`->`ي`, `ؤ`->`و`, `ک`->`ك`, and maps both Arabic-Indic digit sets to ASCII. It is idempotent and never used for display. Governorate keys additionally strip spaces, hyphens, `'`, U+2019, `.` and the Arabic article `ال` and `ولاية` (`crates/tn-mcp-common/src/governorates.rs:108-123`). Raw values are preserved because only the comparison copy is folded. Gaps confirmed by running `fold` in a scratch program (cargo run --offline, path dependency on crates/tn-mcp-common; re-run by the verifier): decomposed `é` (e + U+0301) does not equal precomposed `é`; NBSP is kept inside `Sidi` NBSP `Bouzid`; full-width Latin is untouched; the Arabic ligature U+FEFB does not fold to `لا`; the Tunisian gaf `ڨ` is unknown (`governorate("ڨابس")` is None); U+02BC apostrophe is not stripped though U+2019 is. Real captured fixtures contain tatweel, vowel marks and precomposed accents only, so these gaps are latent.

**Evidence.**

- code — `crates/tn-mcp-common/src/text.rs:138-176` — The complete fold rule set: lowercase, accent map, CP850 repair, ligatures, Arabic variants, Arabic-Indic digits.
- test — `crates/tn-mcp-common/src/text.rs::arabic_letters_are_kept_and_only_their_variance_unified` — Passed: hamza forms, ta marbuta, alef maqsura, vowel marks, tatweel, Persian yeh/kaf and digits fold as stated; plain Arabic words are unchanged.
- test — `crates/tn-mcp-common/src/text.rs::folding_is_idempotent` — Passed: folding twice equals folding once for French, Arabic and digit inputs.
- test — `tests/conformance/tests/one_implementation.rs::accent_folding_has_one_implementation` — Passed: guards against a second accent map diverging from fold.
- code — `crates/tn-mcp-common/src/governorates.rs:108-123` — Governorate keys drop space, hyphen, apostrophes, the Arabic article and 'wilaya of'.
- command — `a small probe program written for this audit and run with cargo run --offline, calling tn_mcp_common::fold and tn_mcp_common::governorate` — Output: NFD==NFC false; NBSP kept true; U+FEFB==لا false; U+02BC folds like ' false; governorate('ڨابس') None; governorate with U+2019 found; with U+02BC not found.
- absence — `grep -rniwE 'nfkc|nfkd|nfc|nfd|unicode_normalization|unicode-normalization|icu_normalizer' --include=*.rs --include=Cargo.toml crates servers Cargo.toml` — No matches: no Unicode normalisation step or crate. (The original pattern without -w matched unrelated words such as AtomicU64 and conspicuous.)

**Assessment.**

Fact: the Arabic and French variant rules in the code match what the real fixtures contain (tatweel `المنستيـر`, shadda `منّوبة`, precomposed accents). The folding is deliberately lossy (`ة`=`ه`, `ى`=`ي` merge distinct letters, stated in the doc comment), which raises recall at the cost of rare false equalities; it is applied to both sides so it is symmetric. Gaps: no NFC step, so input from a client that sends decomposed text will miss; NBSP and zero-width characters inside names are not handled at match time (the sanitiser drops some format characters but keeps ZWNJ deliberately); ڨ/ق/ك/غ variants that UK PCGN documents for Tunisian place names are not covered (inference: user queries typed on Tunisian keyboards may use them). The folding output also is not exposed as a separate normalised search field; each tool folds on the fly, and the CKAN server-side query (Solr) does not fold at all, which is compensated only by a 100-odd-word spelling list. Standard reference: Unicode UAX #15 defines NFC/NFKC.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) write the normalisation policy (rule table, what is lossy, what is not) in docs; (2) apply NFC then NFKC-compatible folding of NBSP, full-width forms, presentation forms and U+02BC at the start of `fold`, using a maintained Unicode normalisation crate (dependency decision for the Technical Lead; alternative: a small hand-written map, which avoids a dependency but risks the divergence the module doc describes); (3) decide the Tunisian gaf policy (map ڨ to ق only inside the place-name matcher, since NFKC does not); (4) add each rule with a failing-first test. Keep display text untouched.

**Validation.** Unit tests: fold of NFD, NBSP, full-width, U+FEFB and U+02BC inputs equals the precomposed baseline; `governorate("ڨابس")` equals Gabès; the idempotence test extended to the new inputs; all existing fold tests unchanged.

**External sources.**

- Unicode Normalization Forms (UAX #15) — Unicode Consortium — <https://www.unicode.org/reports/tr15/> — retrieved 2026-12-12
- Tunisia toponymic factfile — UK Permanent Committee on Geographical Names — <https://assets.publishing.service.gov.uk/media/68b996eb11b4ded2da19fe35/Tunisia_toponymic_factfile.pdf> — retrieved 2026-12-12

**Related questions.** [Q241](#q241), [Q239](#q239), [Q251](#q251), [Q246](#q246)

**GitHub work.**

- [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229) Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q241"></a>

### Q241 — How will transliteration between Arabic and Latin scripts, French spellings, alternate romanizations, and spelling variants support search and entity matching without creating false entity merges?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document decides a transliteration or entity-merge policy: the MCP-03 spec line says only 'use fuzzy matching' and says nothing on false merges, nothing implements it, and a code comment in the Interior join argues the opposite; so UNDECIDED. Cross-script matching exists for the 24 governorates only, so PARTIAL. Named passing tests cover the governorate cases; the substring-risk statements come from a probe the verifier re-ran.

**Current state (fact).**

There is no transliteration engine. Cross-script matching is a hand-written alias table for the 24 governorates, with French, Arabic, 'published' catalogue spellings and Latin variants (`Safaqis`, `Banzart`, `Qairouan`; `crates/tn-mcp-common/src/governorates.rs:64-89`). `governorate()` returns None for anything else, and the doc says 'Never a guess' (`governorates.rs:121-127`). A test asserts no key names two governorates and that Sfax/Sousse, Kebili/Gabès never match (`governorates.rs::every_name_finds_its_own_governorate_and_no_other`, `::a_name_matches_across_scripts_spellings_and_articles`, both passed). The Interior join folds names and applies one pinned misspelling fix (`tatouine`->`tataouine`, `crates/tn-html-crawl/src/divisions.rs:535`, `:546-570`). For every non-governorate name, `same_place` falls back to folded substring containment (`governorates.rs:144-150`). A scratch probe (cargo run --offline, path dependency on crates/tn-mcp-common; re-run by the verifier) shows `same_place("Tunisie","Tunis")`, `same_place("Sfax Sud","Sfax")` and `same_place("Ben Arous","Arous")` are true, and `same_place("قرطاج","Carthage")` is false. The spec `docs/02-server-specs/MCP-03-ins-dataportal-3.md:118` says to use fuzzy matching for place names and transliteration variance; no fuzzy matching exists (grep for levenshtein/jaro/strsim finds only a code comment), and a code comment in the Interior join argues against edit-distance matching because it would merge governorates differing by one letter (`crates/tn-html-crawl/src/divisions.rs:517-524`). No entity merging or record linkage is performed anywhere, so no false merge is produced at present; the risk is in the substring filter.

**Evidence.**

- code — `crates/tn-mcp-common/src/governorates.rs:64-89` — 24-row alias table; the sole transliteration data in the repository.
- code — `crates/tn-mcp-common/src/governorates.rs:121-150` — governorate() returns None rather than guessing; same_place falls back to folded substring for non-governorates.
- test — `crates/tn-mcp-common/src/governorates.rs::every_name_finds_its_own_governorate_and_no_other` — Passed: every alias resolves to its own governorate and no key names two governorates.
- test — `crates/tn-mcp-common/src/governorates.rs::a_name_matches_across_scripts_spellings_and_articles` — Passed: Sfax/صفاقس, Beja/باجة, Kef/الكاف match; Sfax/سوسة and Kebili/قابس do not.
- code — `crates/tn-html-crawl/src/divisions.rs:535-570` — Interior join key: fold, ASCII letters, drop el/al/le, one named misspelling fix.
- doc — `docs/02-server-specs/MCP-03-ins-dataportal-3.md:118` — Spec states 'Use fuzzy matching for place names and transliteration variance'; nothing implements it.
- absence — `grep -rniE 'levenshtein|jaro|strsim|edit.distance|record linkage|entity resolution|damerau|similarity' --include=*.rs --include=Cargo.toml crates servers` — One match only: a doc comment at crates/tn-html-crawl/src/divisions.rs:522 explaining why no edit-distance join is used. No fuzzy-matching code or crate.
- command — `a small probe program written for this audit and run with cargo run --offline, calling tn_mcp_common::same_place` — Output (verifier re-run): Tunisie~Tunis true, Sfax Sud~Sfax true, Ben Arous~Arous true, قرطاج~Carthage false.
- code — `crates/tn-html-crawl/src/divisions.rs:517-524` — Code comment rejecting fuzzy/edit-distance joins because they would merge governorates that differ by a letter; contrary in direction to the MCP-03 spec line, but a code comment is not an authoritative decision.
- code — `crates/tn-ckan-server/src/taxi.rs:205-212` — The taxi governorate filter calls same_place, so the substring fallback is reachable from a tool filter.

**Assessment.**

Fact: for governorates the design is safe (closed table, exact key, None on miss). Inference: the substring fallback is a search convenience, not entity matching, but it is reachable from filters such as the taxi governorate filter and returns true for `Tunisie` vs `Tunis`, i.e. a country name matching a governorate; a caller treating a hit as identity would merge distinct places. Cities, delegations, communes and institutions have no cross-script mapping, so a user writing `Carthage` cannot reach Arabic-only rows. UK PCGN notes that official Tunisian spellings are French-style and differ from systematic romanisations, so a rule-based transliterator would generate spellings that exist nowhere on the ground; a curated alias table with sources is the safer pattern.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep the no-guess principle and make it explicit: (a) matching returns a confidence class (exact key, alias, substring) in the result so callers can tell identity from containment; (b) extend curated alias tables to delegations and communes from the INS gazetteer (Q243) with the source and date per alias; (c) do not add automatic transliteration or fuzzy merging unless a measured benchmark (Q252) shows net benefit and a merge is never written without a code match. Alternative: add edit-distance suggestions as 'did you mean' only, never as matches (INS cube lookup already returns substring-based suggestions, not matches, on a miss at `crates/tn-ins-client/src/catalogue.rs:145-169`; it is not edit-distance).

**Validation.** Tests: a table-driven set of must-match and must-not-match pairs (Tunisie/Tunis, Ben Arous/Arous, Sfax Sud/Sfax, Béja/Beja Nord) and a confidence label assertion; a review of every alias with a recorded source.

**External sources.**

- Tunisia toponymic factfile — UK Permanent Committee on Geographical Names — <https://assets.publishing.service.gov.uk/media/68b996eb11b4ded2da19fe35/Tunisia_toponymic_factfile.pdf> — retrieved 2026-12-12

**Related questions.** [Q240](#q240), [Q243](#q243), [Q244](#q244), [Q251](#q251), [Q252](12-performance-architecture.md#q252)

**GitHub work.**

- [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228) Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)
- [#275](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/275) Coordinate column heuristics and the Tunisia bounding box are checked against real data and sourced — Investigation P3 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q242"></a>

### Q242 — How will language detection, multilingual synonyms, field translations, and query matching behave when a user query and the underlying source data use different languages?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Product Owner |

**Why these statuses.** No document decides query-language behaviour beyond the prompt text; the instruction to translate is code and tests, not a stated decision, so UNDECIDED. Only instruction-level behaviour exists (the model translates), so PARTIAL; the conformance tests that verify the instruction text passed. Choosing between model-side and server-side translation is a product trade-off.

**Current state (fact).**

The servers do not translate, hold synonyms or translate fields, and have no language detector; the only detection is a script check in the Interior server (any U+0600-06FF character makes a query Arabic, `crates/tn-html-crawl/src/interieur_server.rs:1366-1369`), which routes the query to the Arabic listing. The strategy is to instruct the calling model: each server's instructions say content is French and Arabic, matching is by words not meanings, and an English query must be translated first (`crates/tn-ckan-server/src/server.rs:37-40`, `crates/tn-html-crawl/src/interieur_server.rs:72`, `crates/tn-ins-client/src/server.rs:53`), and each free-text `query` argument names the language to write it in. Two conformance tests check the wording (`tests/conformance/tests/english_queries.rs::every_server_says_to_translate_an_english_query` and `::every_query_argument_names_the_language_to_write_it_in`, both passed). The test header records the measured motivation on 2026-12-11: `water` found nothing on the national catalogue where `eau` found 128 and `مياه` 43 (`english_queries.rs:1-12`). The one server-side language aid is accent handling: a 100-odd-word list of accented query words is searched under every spelling the catalogue indexes (`crates/tn-ckan-server/src/catalog.rs:239-262` using `catalogue_spellings`, `crates/tn-mcp-common/src/text.rs:366-400`). The Interior `search_datasets` path matches an Arabic-script query against the Arabic listing's titles joined by slug and returns them as `title_ar` (`interieur_server.rs:780-800`, `:220-226`), while its deep-research `search` tool folds and matches only the French title, category and producer (`interieur_server.rs:450-480`); the test `an_arabic_interior_query_finds_datasets_by_their_arabic_titles` passed. Cross-language: a French query never reaches Arabic-only titles, and an Arabic query never reaches French-only fields, except for governorate names (Q241).

**Evidence.**

- code — `crates/tn-ckan-server/src/server.rs:37-40` — Server instructions: content is French and Arabic, search matches words not meanings, translate English first.
- test — `tests/conformance/tests/english_queries.rs::every_server_says_to_translate_an_english_query` — Passed: every server's instructions tell the model to translate an English query.
- test — `tests/conformance/tests/english_queries.rs::every_query_argument_names_the_language_to_write_it_in` — Passed: every free-text query argument names the language to write it in.
- code — `tests/conformance/tests/english_queries.rs:1-12` — Records the 2026-12-11 measurement: water found none, eau 128, مياه 43 on the national catalogue.
- code — `crates/tn-mcp-common/src/text.rs:366-400` — Accented-word list searched under every catalogue spelling, with the 14 vs 8 dataset counts for pétrole/petrole.
- test — `tests/conformance/tests/sanitisation_behaviour_others.rs::an_arabic_interior_query_finds_datasets_by_their_arabic_titles` — Passed: an Arabic query finds Interior datasets through their Arabic titles.
- absence — `grep -rniE 'whatlang|lingua|synonym|thesaurus|translate\(|translation_table' --include=*.rs crates servers` — No language-detection library, synonym table or translation function; 'translate' appears only in prompt text. (Script check is_arabic exists in the Interior server, see code evidence.)
- code — `crates/tn-html-crawl/src/interieur_server.rs:780-800` — An Arabic-script query (is_arabic) is matched against the Arabic listing's titles, joined to French rows by slug.
- code — `crates/tn-html-crawl/src/interieur_server.rs:450-480` — The deep-research search tool matches the folded query against French title, category and producer only; no Arabic path.

**Assessment.**

Fact: behaviour depends on the calling model following prompt text; the server cannot know that a query is in the wrong language and returns an empty result, which a model may report as 'no data exists' (the test header names exactly this failure). A zero-hit response carries no hint about trying the other language. Inference: Arabic and French results for the same concept are two disjoint result sets; there is no merge or 'also found under' signal. No bilingual synonym list exists beyond accent spellings, so `pluviométrie` vs `précipitations` vs `أمطار` are unrelated. No evaluation measures cross-language recall.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: keep model-side translation as the baseline (no hidden machine translation of queries, which would add unverifiable behaviour) but (a) when a query returns zero results, add a caveat naming the other language(s) to try; (b) publish a small curated FR/AR/EN glossary for the most-used themes (water, climate, agriculture, transport, health) and use it only for zero-result hints; (c) measure cross-language recall with the bilingual column pairs (Q252). Alternatives: server-side dictionary expansion (higher recall, maintenance and mis-expansion risk) or an embedding index (out of scope for a read-only gateway). Owner decides.

**Validation.** A conformance test that a zero-result search carries the 'try the other language' caveat; a recorded benchmark of recall for the glossary themes in each language before and after.

**Related questions.** [Q239](#q239), [Q245](#q245), [Q252](12-performance-architecture.md#q252), [Q241](#q241)

**GitHub work.**

- [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126) Decide language and script labelling of returned text and the cross-language query policy — Decision P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q243"></a>

### Q243 — How will Tunisia's administrative geography be modelled and versioned—including the relevant governorate, delegation, imada, municipality, and boundary concepts—using authoritative, date-valid references rather than hardcoded assumptions?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document decides the geography model or its authority (#68 item 26 asks whether a non-government source is acceptable for the geography spine and is unticked), so UNDECIDED. A hardcoded 24-row table and a runtime join of four Interior datasets exist, but no codes, validity dates or boundaries, so PARTIAL. Resolving it needs the authoritative INS/Interior sources, so EXTERNALLY_VERIFIABLE.

**Current state (fact).**

Two mechanisms exist. (1) A compiled 24-entry table of governorate names with no code, validity period or source field (`crates/tn-mcp-common/src/governorates.rs:19-33`, `:64-89`); its doc comment says it is ordered by 'official codes (11 Tunis to 83 Tataouine)' (`governorates.rs:59`); the table stores no codes, and its order in fact follows the INS keys 11 (Tunis) to 63 (Kébili) as listed in the INS region dimension fixture, while '83 Tataouine' is the ISO 3166-2 number, so the comment mixes the two code systems. (2) `get_administrative_divisions`, which at run time joins four Interior-portal datasets (delegations listed and counted, imada counts, capitals) into governorates with delegation names, counts and capital coordinates (`crates/tn-html-crawl/src/divisions.rs:1-60`, struct at `:87-127`, `Divisions` at `:209-240`). The two delegation datasets disagree (264 vs 274, eight governorates) and the tool returns both with their source slugs and a `disagreements` list instead of choosing (`divisions.rs:7-24`; test `the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` passed). Imada appear only as per-governorate counts; the module notes the delegation-level Arabic page has 274 rows and `get_interior_dataset` can read it. A municipality directory (262 rows on 2026-08-17) is listed as a source but not modelled (`divisions.rs:201-270`). There are no boundaries or geometries, no ISO 3166-2 or INS codes, no date-valid versions, and no history of changes. Governorate table membership of 24 is hardcoded and tested against the Interior data (`divisions::tests::the_hierarchy_has_every_governorate_the_republic_has` passed). The INS region dimension fixture holds INS keys 11..63 and an `ISO` attribute for the 24 governorates, 264 delegations and about 2,078 level-4 nodes (`fixtures/ins/dimension_regions.xml:1`, a one-line file), and the INS client does parse `ISO` into `Element.iso` (`crates/tn-ins-client/src/elements.rs:82-95`, test `regions_parse_with_their_iso_codes` passed), but the search hits it returns (`Match`, `elements.rs:213-228`) carry no ISO field and observation series carry the region only as the opaque INS key (`crates/tn-ins-client/src/observations.rs:1615-1624`), so no tool output joins on ISO.

**Evidence.**

- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — Governorate record: french, arabic, also, published; no code, validity or source.
- code — `crates/tn-mcp-common/src/governorates.rs:59` — Comment claims order by official codes '11 Tunis to 83 Tataouine'; no code is stored; the order matches INS keys 11..63 (fixture), and 83 is Tataouine's ISO number, so the comment mixes INS and ISO.
- code — `crates/tn-html-crawl/src/divisions.rs:1-60` — Hierarchy assembled at run time from four Interior datasets; disagreement 264 vs 274 delegations returned, not resolved.
- code — `crates/tn-html-crawl/src/divisions.rs:87-127` — Governorate struct: name, also_spelled, delegation_names, counts, capital; no code.
- test — `crates/tn-html-crawl/src/divisions.rs::the_two_delegation_datasets_still_disagree_by_ten_across_eight_governorates` — Passed: the recorded datasets still disagree by 10 across 8 governorates.
- test — `crates/tn-html-crawl/src/divisions.rs::the_hierarchy_has_every_governorate_the_republic_has` — Passed: the join yields 24 governorates.
- code — `fixtures/ins/dimension_regions.xml:1` — INS region dimension (LastUpdated 2024-02-26) with KEY (INS 11..63) and ISO (TN-11..TN-83) per governorate; 17 of 24 governorates have different INS and ISO numbers (checked with a Python regex over the file).
- code — `crates/tn-ins-client/src/observations.rs:1615-1624` — Observation series carry the region coordinate as an opaque INS key string.
- absence — `grep -rniE 'valid_from|valid_until|ISO ?3166|TN-[0-9]{2}|geojson|polygon|boundary' --include=*.rs crates servers` — No validity dates or geometry. Only TN-nn hit is the INS ISO-parsing test (elements.rs:728); 'boundary' hits are unrelated prose. (Counter-example to the original note that ISO is never read.)
- external — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — INS 'Classification Nationale des Unites Administratives - Code geographique tunisien', edition December 2012: 24 governorates, 264 delegations, 2083 sectors, 264 communes at 2012-12-31 with a numeric coding scheme (2-digit governorate, 4-digit delegation, 6-digit sector); INS says it will be reissued every five years with annual updates.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 26 asks whether a non-government source (OCHA/HDX COD-AB) is acceptable for the geography spine; unticked.
- code — `crates/tn-ins-client/src/elements.rs:82-95` — INS Element has an `iso` field, parsed from the ISO attribute at elements.rs:339.
- test — `crates/tn-ins-client/src/elements.rs::regions_parse_with_their_iso_codes` — Passed: Gouvernorat de Tunis parses with ISO TN-11.
- code — `crates/tn-ins-client/src/elements.rs:213-228` — Search hit (Match) returned to callers has key, name, path, measurable, attribution; no ISO.

**Assessment.**

Fact: the project does not hardcode counts; it reads them at run time and surfaces disagreement, which is honest. But there is no stable identifier, so INS series by region, CKAN `spatial_geoName`, taxi governorates and Interior divisions cannot be joined by key (prior audit TOOL-24, still present). Inference from external reference sources: the 264-delegation figure matches the INS 2012 edition and the 274 figure may be a later vintage; no decree text was read, so which is legally current is not established and needs official sources and legal review. Two code systems exist (INS 11..63 and ISO 3166-2:TN with different numbers for 17 of 24 governorates, both present in the INS fixture); the governorates.rs comment already mixes them, which shows the risk. Municipalities (264 in 2012; reported to have been extended after 2015 by secondary sources, unverified) and the 2023 districts are not modelled; boundaries are absent, so the 'boundary concepts' of the question are not served at all.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: create a versioned gazetteer (data file plus loader) holding governorate, delegation, sector and commune records with INS code, ISO 3166-2 code, French and Arabic names, aliases, parent link, `valid_from`/`valid_to`, source and retrieval date, seeded from INS CNUA 2012 and the INS region dimension and reconciled against the Interior datasets; expose the code on divisions, taxi, places and INS results. Treat imada as sector. Boundaries only if an authorised source is chosen (owner decision, #68 item 26). Alternative: keep deriving from the Interior portal only (no new data, but no codes and unstable). Trade-off: committed reference data needs an update procedure and a freshness check against the sources.

**Validation.** A gazetteer test: every governorate resolves from French, Arabic and one Latin variant to one INS code and one ISO code; counts equal the cited INS edition; a drift check compares the gazetteer with the Interior datasets and INS dimension and reports differences with dates.

**External sources.**

- Classification Nationale des Unités Administratives, Code géographique tunisien (Dec 2012) — Institut National de la Statistique — <https://www.ins.tn/publication/classification-nationale-des-unites-administratives> — retrieved 2026-12-11
- ISO 3166-2:TN subdivision codes (secondary listing) — Wikipedia / GeoNames — <https://en.wikipedia.org/wiki/ISO_3166-2:TN> — retrieved 2026-12-11 (ISO Online Browsing Platform returned HTTP 403, so not verified against ISO)

**Related questions.** [Q244](#q244), [Q241](#q241), [Q251](#q251), [Q246](#q246)

**GitHub work.**

- [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224) Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results — Engineering P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)

---

<a id="q244"></a>

### Q244 — Which authoritative Tunisian registries, institution lists, code lists, geographic reference datasets, and identifiers should act as reference data, and how will their authority, scope, and update status be verified?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `EXTERNALLY_VERIFIABLE` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document designates authoritative registries or how to verify them, so UNDECIDED. No registry, code list or identifier is held or verified in code (only the 24 governorate names and runtime Interior joins), so NOT_IMPLEMENTED, shown by absence searches. Which registries are authoritative and open is an external fact, so EXTERNALLY_VERIFIABLE.

**Current state (fact).**

The repository owns no reference registry. Grep for the identifiers the question names returns nothing: no business register (RNE), tax identifier, public-procurement, official-gazette, budget-code, postal-code or institution-list handling (see absence items). The nearest things are portal-passed fields: the national catalogue's `organization` and 23 sector groups (`fixtures/ckan/data-gov-tn/group_list.json`), which are passed through rather than owned, and the 24-name governorate table and Interior hierarchy (Q243). The parked `registre.data.gov.tn` is a data-inventory portal, not the national business register (`docs/02-server-specs/MCP-09-registre-data-gov-tn-9.md:1-6`), a naming trap. There is no authority record, scope or update-status field for any reference list, and the nearest analogue is the `surveyed`/`validated` dates on pinned CKAN column maps, returned as `map_validated_at` (`crates/tn-ckan-server/src/resource_map.rs:98-106`), which concern column layouts, not reference registries. The INS data portal publishes region and indicator dimensions that the INS client reads at run time (`fixtures/ins/dimension_regions.xml`, `fixtures/ins/dimension_indicators_sample.xml`) but nothing records them as reference authorities.

**Evidence.**

- absence — `grep -rniwE 'matricule|matricule fiscal|tuneps|haicop|onmp|jort|journal officiel|registre national|RNE|code postal|postal.?code' --include=*.rs --include=*.toml crates servers` — No matches (word-bounded). The original pattern without -w returned 329 noise lines (e.g. 'RNE' inside other words), so it could not support 'no matches'.
- absence — `grep -rniE 'nomenclature|NAT 2|ISIC|NACE|CTP' --include=*.rs crates servers` — No statistical classification or code list is loaded.
- code — `crates/tn-mcp-common/src/governorates.rs:19-33` — The only reference list owned: governorate names, no authority or version.
- code — `crates/tn-ckan-server/src/resource_map.rs:98-106` — Pinned resource maps carry `surveyed` and `validated` dates, returned as map_validated_at: a freshness stamp for column maps, not for any reference registry.
- doc — `docs/02-server-specs/MCP-09-registre-data-gov-tn-9.md:1-6` — The parked 'registre' portal is a Public Data Inventory Register, not the national business register.
- external — <https://www.ins.tn/nomenclatures> — INS Nomenclatures page lists NAT (Tunisian activity classification, NT 120.01), CTP 2009 and the geographic code; the page text for the geographic card is itself the NAT description (page defect).
- external — <https://www.icnl.org/wp-content/uploads/Loi-n°-2018-52-du-29-octobre-2018-2-1.docx> — Law 2018-52 on the national business register (copy hosted by ICNL, not the gazette): Art. 14 names the tax identifier as the single company identifier; Art. 49 requires the Centre to make register data available to the public. Whether it publishes open reference data was not established.

**Assessment.**

Fact: no reference data governance exists. External notes (not verified by the repository): INS publishes the geographic code and activity/product classifications; the tax identifier is the company key by statute; budget classification is set by a 2019 finance ministry order; procurement and gazette authorities and whether any publishes open data were not established. Two systems of codes for governorates exist (Q243). Inference: identifiers such as the tax identifier relate to legal entities and may involve personal data for sole traders; any ingestion needs legal review before design. Authority checks cannot be automated until a source list exists, and several candidate hosts were unreachable from the audit container, so currency was not verified.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: first an investigation, not code: produce a reference-data register (document) listing each candidate authority (INS geographic code and NAT/CTP, ministry of finance budget nomenclature, RNE/tax identifier, procurement platform and regulator, official gazette, postal operator), its legal basis, publication format, licence, last-update signal and whether it is machine-readable; then choose which become committed reference tables with an update check. Alternative: keep passing portal-provided organisation and group fields and own no registries (lowest cost, but no stable identifiers). Legal Counsel to review personal-data and reuse terms before ingesting any company or person identifier.

**Validation.** The register document exists with a retrieval date and URL per authority; for each adopted table, a test that checks its recorded source date and a drift job that compares against the source.

**External sources.**

- Classification Nationale des Unités Administratives and Nomenclatures — Institut National de la Statistique — <https://www.ins.tn/nomenclatures> — retrieved 2026-12-11
- Loi n° 2018-52 du 29 octobre 2018 relative au Registre national des entreprises (copy) — ICNL — <https://www.icnl.org/wp-content/uploads/Loi-n°-2018-52-du-29-octobre-2018-2-1.docx> — retrieved 2026-12-12

**Related questions.** [Q243](#q243), [Q245](#q245), [Q251](#q251)

**GitHub work.**

- [#223](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/223) Dated inventory of Tunisian reference registries with authority, licence, format and update status — Investigation P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)
- [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q245"></a>

### Q245 — How will Tunisian institution names, legal-entity forms, procurement terms, public-finance classifications, and administrative vocabulary be mapped across Arabic and French while preserving official spellings and source context?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `NOT_IMPLEMENTED` |
| Evidence status | `CODE_VERIFIED` |
| Investigation class | `HUMAN_DECISION_REQUIRED` |
| Decision owner (role) | Data Steward |

**Why these statuses.** No document decides an institutional or administrative vocabulary mapping, so UNDECIDED. No such mapping exists in code (searches find none), so NOT_IMPLEMENTED and CODE_VERIFIED by absence. Choosing which vocabularies to curate and who reviews the Arabic is a stewardship decision.

**Current state (fact).**

No mapping of institution names, legal-entity forms, procurement terms or public-finance classifications between Arabic and French exists. Institution names appear only as portal-provided strings: CKAN `organization` is passed through (`crates/tn-ckan-server/src/server.rs:927`), the Environment server matches an agency label by folded substring (`crates/tn-html-crawl/src/environnement_server.rs:488-503`), and the Interior server folds titles. Official spellings are preserved because values are returned as published; the cost is that the same ministry named in French and in Arabic is two unrelated strings. The only bilingual glossary-like data in the repository is the governorate table and the 'accent words' list (`crates/tn-mcp-common/src/text.rs:366-400`), both about search spelling, not official vocabulary. A FR/AR/EN glossary is a planned documentation item (DOC-13 in the M19 epic #81) and not yet written. The grep results below show no code handling terms such as ministère/وزارة, société anonyme, appel d'offres, or budget codes.

**Evidence.**

- absence — `grep -rniE 'وزارة|ministère|ministere|société anonyme|SARL|appel d.offres|marché public|nomenclature budg' --include=*.rs crates servers` — Matches are only prompts, comments and test strings; no mapping table or vocabulary file.
- code — `crates/tn-html-crawl/src/environnement_server.rs:488-503` — Agency and file names are matched by folded substring; no cross-language agency table.
- code — `crates/tn-ckan-server/src/server.rs:927` — Organisation name is returned as the portal supplies it.
- code — `crates/tn-mcp-common/src/text.rs:366-400` — The accent-spelling list is search-spelling data taken from catalogue counts, not an official vocabulary.
- issue — [#81](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/81) — M19 epic lists DOC-13 (FR/AR/EN glossary and French and Arabic guides) as not started.
- issue — [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) — Item 28 asks who the primary reader is and who reviews the Arabic; unticked.
- external — <https://www.finances.gov.tn/fr/budgets_ministeres> — Ministry of Finance page listing per-ministry budget documents; entries seen were Arabic PDFs, so budget vocabulary is published in Arabic by default (retrieved and checked for this audit, 2026-12-12).

**Assessment.**

Fact: preservation of official spellings is satisfied by pass-through. The mapping part is absent, so a French query for `Ministère de l'Agriculture` cannot reach rows whose institution is only in Arabic, and the reverse. Inference: an institution mapping is only trustworthy if it hangs on an authoritative identifier (Q244) and carries source and date, because institution names change with government reorganisations; a free-standing translation list would age silently. Who reviews Arabic translations is an open owner question.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: do not build a general translator. If the owner wants this, curate a small bilingual vocabulary (ministries, the main legal forms, procurement and budget terms) as a versioned data file with fields official_fr, official_ar, variants, source URL, retrieved date and reviewer, keyed to registry identifiers once Q244 exists; use it for query expansion hints and display labels while returning the original string unchanged. Alternative: no vocabulary, guidance only in the FR/AR glossary document (DOC-13). Trade-off: curated data needs a named Arabic reviewer.

**Validation.** Owner sign-off on scope and reviewer; per-entry source and date present in the data file; test that returned values equal source text and that lookups of a French and an Arabic institution name resolve to the same identifier.

**External sources.**

- Budgets par ministère — Ministère des Finances (Tunisie) — <https://www.finances.gov.tn/fr/budgets_ministeres> — retrieved 2026-12-12

**Related questions.** [Q244](#q244), [Q239](#q239), [Q242](#q242), [Q252](12-performance-architecture.md#q252)

**GitHub work.**

- [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries — Decision P2 — milestone [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1)

---

<a id="q246"></a>

### Q246 — How will Tunisia-relevant conventions for dates, timezone, number formats, decimal and thousands separators, currency (including TND where applicable), units, precision, and multilingual representations be normalized and exposed without misinterpreting source formats?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document sets conventions for dates, numbers, currency or units, so UNDECIDED. Decimal-comma parsing, Excel date rendering and DMS coordinates exist; thousands separators, timezone, currency and units are not handled, so PARTIAL. Named tests passed and a probe I ran shows the misread.

**Current state (fact).**

Numbers: several places accept a decimal comma by `replace(',', ".")` then parsing (`crates/tn-tabular/src/table.rs:43-49` and `:252-254`, `crates/tn-ckan-server/src/places.rs:255-261`, `crates/tn-ckan-server/src/climate.rs:351`, `crates/tn-html-crawl/src/divisions.rs:702-703`); the test `text_that_looks_numeric_still_reads_as_a_number` passed. Running `Cell::as_f64` in a scratch program (cargo run --offline, path dependency on crates/tn-tabular; re-run by the verifier) gave `"1,234"` -> 1.234 (a thousands comma read as a decimal, silently), `"4 069 681"` -> None, `"1 234,5"` -> None, `"1.234,5"` -> None. Space thousands are real: `"4 069 681"` appears in the agridata schema fixture. Dates: Excel serial dates are rendered as ISO 8601 text (`crates/tn-tabular/src/parse.rs:618-632`; tests `a_date_cell_reads_as_a_date_and_not_as_a_day_count` and `the_1904_date_system_lands_on_a_different_day` passed), but every other date is returned as the portal wrote it, for example the INS `TIMESTAMP` attribute is carried as a string (`crates/tn-ins-client/src/elements.rs:345`) in `DD/MM/YYYY hh:mm:ss` form (`fixtures/ins/dimension_indicators_sample.xml:1`), while `LastUpdated` is ISO without a zone. Timezone, currency and units: no handling. A word-bounded search for Africa/Tunis, timezone, chrono, TND, dinar or millime in code finds only a Cargo.toml comment; INS units are passed as an attribute string (`UNIT="Dt"` and `"DT"` both occur). Tunisia has no daylight saving since 2008 (CET, UTC+1) per the IANA database, but no timezone is stated in any output. Multilingual representations (Arabic month names such as `جانفي`, French month names) are not parsed.

**Evidence.**

- code — `crates/tn-tabular/src/table.rs:43-49` — as_f64 replaces every comma with a dot before parsing.
- test — `crates/tn-tabular/src/table.rs::text_that_looks_numeric_still_reads_as_a_number` — Passed: '30.5' and the French '1,5' read as numbers.
- command — `a small probe program written for this audit and run with cargo run --offline, calling tn_tabular::Cell::as_f64` — Output (verifier re-run): '1,234' -> Some(1.234); '4 069 681' -> None; '1.234,5' -> None; '1 234,5' -> None; '12,5' -> Some(12.5).
- code — `crates/tn-tabular/src/parse.rs:618-632` — Excel date and duration cells are rendered as ISO 8601 text and [h]:mm:ss.
- test — `crates/tn-tabular/src/parse.rs::a_date_cell_reads_as_a_date_and_not_as_a_day_count` — Passed: serials 1, 45000 and 45943.5 render as dates, not numbers.
- code — `crates/tn-ins-client/src/elements.rs:340-348` — INS attribution TIMESTAMP and UNIT are carried as raw strings.
- code — `fixtures/ins/dimension_indicators_sample.xml:1` — Recorded INS indicator dimension with DD/MM/YYYY hh:mm:ss TIMESTAMP values (e.g. 21/01/2016 05:54:33) and units 'DT' (53) and 'Dt' (2).
- absence — `grep -rniwE 'Africa/Tunis|timezone|time_zone|chrono|chrono-tz|ISO 4217|TND|dinars?|millimes?' --include=*.rs --include=Cargo.toml crates servers Cargo.toml` — One hit only: a Cargo.toml comment about chrono being optional in a dependency. No timezone, currency or unit-normalisation code. (The original pattern without -w matched 'ordinary' via 'dinar', so its note was inaccurate.)
- external — <https://data.iana.org/time-zones/tzdb/> — IANA tz database: Africa/Tunis has had no daylight saving since 2008-10-26 (CET, UTC+1); checked with zdump on the audit container's tzdata 2026e.

**Assessment.**

Fact: source values are mostly passed through unchanged, which avoids inventing meaning but leaves every consumer to guess the format. The one active interpretation, comma-to-dot, is wrong for the thousands comma and would be silent; it feeds the declared column type (a column of `1,234` would be typed Float). Because the repository applies this only to text cells already typed by the portal as text, real exposure depends on the data; agridata types readings as text, so exposure exists. Dates in `DD/MM/YYYY` are ambiguous with `MM/DD/YYYY`; nothing labels the convention. A currency in dinar has three minor-unit digits (1 dinar = 1,000 millimes; from ISO 4217, not verified against the standard text here), and `millime` columns exist in agridata, so a numeric column can silently mix units. No measurement of how often these formats cause wrong answers exists.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: (1) treat the thousands-comma case as a bug: parse a number only when the format is unambiguous (single decimal comma or dot, optional space/NBSP thousands groups of three) and otherwise return the text with a caveat; (2) never reinterpret dates: add an optional `format_hint` or caveat naming the observed pattern (DD/MM/YYYY, ISO, month names) and state the timezone convention (Africa/Tunis, UTC+1) in server documentation; (3) carry units and currency as the source states, adding a `unit_as_published` plus optional normalised code only from a curated table (Dt/DT/TND/millime); (4) document these rules once. Alternative: fully normalise on read (higher value, risk of misreading and of altering source meaning). Trade-off: more caveats in responses.

**Validation.** Table-driven unit tests: '1,234', '1 234,5', '1.234,5', '4 069 681', 'جانفي 2024' and '01/02/2018' produce documented outcomes (parsed value or text plus caveat), never a wrong number; a fixture test over fixtures/ckan and fixtures/ins confirming no previously numeric column changes type unexpectedly.

**External sources.**

- IANA Time Zone Database (tzdata 2026e, zone Africa/Tunis) — IANA — <https://data.iana.org/time-zones/tzdb/> — retrieved 2026-12-12

**Related questions.** [Q239](#q239), [Q240](#q240), [Q251](#q251), [Q243](#q243)

**GitHub work.**

- [#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196) Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats — Bug P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

<a id="q251"></a>

### Q251 — Which localized test fixtures and semantic-quality checks will cover Arabic and French values, names, transliteration, administrative codes, date and number formats, units, geography, and cross-language entity resolution?

| Field | Value |
|---|---|
| Subcategory | Tunisia-specific supplement |
| Decision status | `UNDECIDED` |
| Implementation status | `PARTIAL` |
| Evidence status | `TEST_VERIFIED` |
| Investigation class | `CODE_VERIFIABLE` |
| Decision owner (role) | Technical Lead |

**Why these statuses.** No document defines a localized-fixture or semantic-quality policy, so UNDECIDED. Real Arabic and French fixtures and many passing multilingual unit tests exist but important categories are absent, so PARTIAL; the passing tests named below demonstrate the covered behaviour.

**Current state (fact).**

Covered by captured fixtures: Arabic and French text in the Interior HTML captures (`crates/tn-html-crawl/fixtures/interieur-arabic-imadas-2026-08-17.html`, `interieur-listing-ar-2026-12-11.html`), bilingual CKAN DataStore schemas (`fixtures/ckan/transport_datastore_schemas.json:937-952`, agridata, openculture), a bilingual CSV (`fixtures/csv/agridata_sample.csv:1`), the INS region dimension and INS indicator dimension with DD/MM/YYYY stamps (`fixtures/ins/`), a bilingual XLSX (`fixtures/xlsx/inventaire_ANGED.xlsx`), and a recorded national-catalogue record whose `title_ar` repeats the French title. Real-data spelling variants include `Béja/Beja`, `Kef/ElKef/Le kef`, `Mednine`, `Tatouine`. Tests that passed: fold on Arabic variants and French accents (`text.rs::arabic_letters_are_kept_and_only_their_variance_unified`), cross-script governorates (`governorates.rs::a_name_matches_across_scripts_spellings_and_articles`), the Interior join under every portal spelling (`divisions.rs::a_governorate_is_found_under_every_spelling_the_portal_uses`, `::every_governorate_is_found_by_its_arabic_name`), the taxi Arabic and Latin filters (`taxi.rs::a_governorate_filter_matches_in_either_script`), catalogue spatial names (`catalog.rs::a_governorate_is_filtered_under_every_name_it_goes_by`, `::arabic_spatial_values_survive_intact`), and Excel dates. Not covered by any semantic test: decomposed (NFD) text (present only as no-panic hostile input in `crates/tn-ckan-server/tests/column_properties.rs:371`), NBSP in names, Tunisian gaf `ڨ`, Arabic-Indic digits in real data, thousands-separated numbers inside a conformance test, delegation or commune cross-script matching, timezone, currency, and any cross-language entity-resolution check (there is no entity resolution). No semantic-quality metric (recall or precision of cross-language matching) exists.

**Evidence.**

- test — `crates/tn-mcp-common/src/text.rs::arabic_letters_are_kept_and_only_their_variance_unified` — Passed: Arabic variance rules, synthetic strings including Persian letters and Arabic-Indic digits.
- test — `crates/tn-html-crawl/src/divisions.rs::a_governorate_is_found_under_every_spelling_the_portal_uses` — Passed: join finds 24 of 24 governorates under the portal's own spellings.
- test — `crates/tn-ckan-server/src/taxi.rs::a_governorate_filter_matches_in_either_script` — Passed: taxi governorate filter matches Arabic and Latin names.
- test — `crates/tn-ckan-server/src/catalog.rs::arabic_spatial_values_survive_intact` — Passed: Arabic spatial values are not damaged on the way to the portal query.
- test — `tests/conformance/tests/sanitisation_behaviour_others.rs::an_arabic_interior_query_finds_datasets_by_their_arabic_titles` — Passed: Arabic query against Arabic titles, end to end on a recorded page.
- code — `crates/tn-html-crawl/fixtures/interieur-arabic-imadas-2026-08-17.html` — Largest Arabic fixture (about 23,000 Arabic characters, tatweel and vowel marks present).
- code — `fixtures/ins/dimension_indicators_sample.xml:1` — Recorded INS dimension with DD/MM/YYYY timestamps and mixed Dt/DT units.
- absence — `grep -rn 'ڨ\|u{0301}\|u{06A8}\|u{301}' --include=*.rs crates servers tests/conformance` — No gaf anywhere. Decomposed accents appear only as hostile input in a no-panic test (crates/tn-ckan-server/tests/column_properties.rs:371) and a cache-key rejection test (crates/tn-mcp-security/src/validate.rs:268); no test asserts that NFD text matches its precomposed form.
- command — `a small probe program written for this audit and run with cargo run --offline, of tn_mcp_common::fold, governorate and tn_tabular::Cell::as_f64` — Verifier re-run: NFD!=NFC, NBSP kept, ڨابس unresolved, '1,234' -> 1.234; none of these cases is asserted by an existing test.
- test — `crates/tn-ckan-server/tests/column_properties.rs::no_input_makes_a_resolver_panic` — Passed: includes NFD, BOM, RTL-override and Arabic column names, but checks only that resolvers do not panic, not semantic matching.

**Assessment.**

Fact: coverage of real French/Arabic text is good for governorates and Arabic letter variance; weaker areas are listed above and match the probe results. Some fold rules (Persian yeh and kaf, Arabic-Indic digits) are exercised only by synthetic strings because no captured fixture contains them (inference from searching the fixtures). Fixtures are dated 2026-08 to 2026-12, so they are snapshots; the Interior and INS portals were not reachable from the audit container, so live variants beyond the captures were not checked. There is no gold set for entity resolution and no scoring harness, so 'semantic quality' cannot currently be asserted.

**Target recommendation (proposal, not an approved decision).**

PROPOSAL: add a small localized corpus directory with provenance for each file (source, date) and table-driven tests grouped by category: normalisation (NFC/NFD, NBSP, gaf, tatweel), places (24 governorates in three scripts plus must-not-match pairs), codes (once the gazetteer exists), numbers (decimal comma, space thousands, ambiguous cases), dates (DD/MM/YYYY, ISO, Arabic and French month names), units and currency (Dt, DT, millime). Add a semantic-quality check that reports recall and precision of cross-language lookups on the bilingual column pairs (Q252). Use real captured strings where possible; mark synthetic ones.

**Validation.** The new tests exist, each category has at least one real-data and one synthetic case, and a test run reports counts per category; a failing-first demonstration for each new rule.

**Related questions.** [Q252](12-performance-architecture.md#q252), [Q240](#q240), [Q241](#q241), [Q243](#q243), [Q246](#q246)

**GitHub work.**

- [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232) Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates — Validation P2 — milestone [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5)
- [#269](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/269) Recorded real-portal fixtures cover Arabic encodings and the workbook layouts Tunisian publishers use — Validation P2 — milestone [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3)

---

## GitHub issues and milestones for this category

| Issue | Type | Priority | Milestone | Questions in this category |
|---|---|---|---|---|
| [#122](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/122) Decide the canonical-model strategy and which entity types receive shared identity first | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q033](#q033), [Q035](#q035), [Q036](#q036), [Q041](#q041) |
| [#233](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/233) Periods, units, currency and language tags returned as normalised companions beside verbatim source values | Engineering | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q034](#q034) |
| [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224) Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results | Engineering | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q034](#q034), [Q040](#q040), [Q043](#q043), [Q243](#q243) |
| [#343](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/343) Place results keep the source columns their resource map does not project, or name the tool that returns them | Engineering | P3 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q035](#q035) |
| [#123](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/123) Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources | Decision | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q037](#q037), [Q039](#q039) |
| [#235](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/235) Schema tools return portal field labels and units, and reference lists are readable as MCP resources | Engineering | P2 | [Stable contracts, client compatibility and developer readiness](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/7) | [Q038](#q038) |
| [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228) Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places | Engineering | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q039](#q039), [Q043](#q043), [Q241](#q241) |
| [#275](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/275) Coordinate column heuristics and the Tunisia bounding box are checked against real data and sourced | Investigation | P3 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q039](#q039), [Q241](#q241) |
| [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229) Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms | Engineering | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q040](#q040), [Q240](#q240) |
| [#124](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/124) Decide how cross-dataset relationships are represented: fields on results or a persisted link index | Decision | P3 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q042](#q042) |
| [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126) Decide language and script labelling of returned text and the cross-language query policy | Decision | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q239](#q239), [Q242](#q242) |
| [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries | Decision | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q243](#q243), [Q244](#q244), [Q245](#q245) |
| [#223](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/223) Dated inventory of Tunisian reference registries with authority, licence, format and update status | Investigation | P2 | [Architecture baseline and owner decisions](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/1) | [Q244](#q244) |
| [#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196) Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats | Bug | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q246](#q246) |
| [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232) Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates | Validation | P2 | [Shared semantics and Tunisian reference data](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/5) | [Q251](#q251) |
| [#269](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/269) Recorded real-portal fixtures cover Arabic encodings and the workbook layouts Tunisian publishers use | Validation | P2 | [Truthful, complete and faithful results](https://github.com/aymenbelarbi/tn-gov-data-mcp/milestone/3) | [Q251](#q251) |

# ADR-0003: Multilingual text and Tunisian reference data

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED IN PART |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Data Steward |
| Questions | [Q040](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q040), [Q043](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q043), [Q239](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q239), [Q240](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q240), [Q241](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q241), [Q242](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q242), [Q243](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q243), [Q244](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q244), [Q245](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q245), [Q246](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q246), [Q251](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q251) |
| Decision issue | [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125) Decide the authoritative, versioned source for Tunisian administrative geography and reference registries |

## Context and problem

Tunisian public sources publish in Arabic and French, often side by side, and identify places by names whose spellings vary between scripts and institutions. The repository handles this in three narrow ways today:

- Language. Arabic is carried as sibling fields such as `title_ar` and `notes_ar` (`crates/tn-ckan-client/src/models.rs:116-122`), not as language-tagged values. Real catalogue records hold French text in `title_ar` fields ([Q239](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q239)). The only language check in code is a script test on queries for the Interior ministry server (`crates/tn-html-crawl/src/interieur_server.rs:1366-1369`). Servers instruct the client model to translate English queries into French or Arabic, and passing conformance tests hold that instruction in place ([Q242](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q242)).
- Text comparison. One shared `fold` function maps French accents, ligatures and Arabic letter variants for comparison only; displayed text is not rewritten (`crates/tn-mcp-common/src/text.rs:138-176`). An audit probe showed that decomposed accents, non-breaking spaces and the Tunisian gaf letter are not handled ([Q240](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q240), [CR-041](../audit-2026-12/code-review.md#cr-041)).
- Geography. A table of the 24 governorates carries French, Arabic, alias and portal spellings but no code and no validity period (`crates/tn-mcp-common/src/governorates.rs:19-33`). Its comment says the entries are ordered by official codes (`crates/tn-mcp-common/src/governorates.rs:59`), which no stored field supports ([CR-132](../audit-2026-12/code-review.md#cr-132)). When either text is not a governorate, `same_place()` falls back to folded substring containment (`crates/tn-mcp-common/src/governorates.rs:138-149`); the probe matched "Tunisie" to "Tunis" ([Q241](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q241)). The statistics institute's region elements carry a key and an `iso` attribute (`crates/tn-ins-client/src/elements.rs:82-92`), but no tool output links them to the governorate table ([Q243](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q243)). The Interior ministry hierarchy reports 264 and 274 delegations from two of its own datasets and keeps both ([Q043](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q043)).

No company, tax, procurement, gazette or postal identifier is handled anywhere in the repository ([Q244](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q244)). External research for this audit found that the statistics institute's 2012 national classification of administrative units (<https://www.ins.tn/publication/classification-nationale-des-unites-administratives>) gives two-digit governorate codes, and that these differ from ISO 3166-2:TN codes for 17 of the 24 governorates; the ISO codes were confirmed only through secondary sources (for example <https://en.wikipedia.org/wiki/ISO_3166-2:TN>), not through the standards body, whose pages could not be reached. Compared with those two lists, the table's order (`crates/tn-mcp-common/src/governorates.rs:64-89`) is the institute's code order, which ends with Kébili, while the comment's "83 Tataouine" is an ISO number; the comment mixes the two systems. The same research found that the 264 versus 274 disagreement is consistent with two vintages of the delegation list, but the decrees that would settle the current legal count were not located, so the current figure is not established and needs qualified legal review before it is asserted.

All records in this area are undecided. The problem: which reference data is authoritative, how language is labelled, and how far the product goes in matching across scripts have not been decided, and silent non-matches and false matches follow ([R-10](../audit-2026-12/architecture-risk-register.md#r-10), [R-12](../audit-2026-12/architecture-risk-register.md#r-12)).

## Decision drivers

- No false merges: a wrong place match is worse than a reported non-match.
- Preserve official source text exactly; normalised forms are for comparison only.
- Stable, dated keys so that statistics, Interior and catalogue results can be joined.
- Evidence before assertion: reference data must cite its authority and date.
- Arabic review capacity, which item 28 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) notes is unassigned.

## Constraints and requirements

- Reference data used for joins must name its authority, edition date and refresh source.
- Anything that interprets Tunisian law (current administrative counts, identifier semantics, personal-data status of a tax identifier) needs qualified legal review; this record makes no legal reading.
- Automatic transliteration and probabilistic matching are not proposed by any answer record.
- Changes to `fold` are behaviour changes for every search; they need failing-first tests.

## Options considered

**Geography authority ([Q243](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q243), [Q244](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q244)).**

- Option G1: seed a versioned gazetteer from the statistics institute's classification and its published region dimension (institute and ISO codes, validity dates, source). Gains: an official, coded seed with an institute-published ISO mapping. Costs: the latest edition located is dated 2012, so later changes must be added from other sources and reviewed.
- Option G2: derive the gazetteer from the Interior ministry portal at call time (current practice for the hierarchy). Gains: no curated asset. Costs: two disagreeing lists and no codes.
- Option G3: adopt a non-government boundary dataset for the spine (named in item 26 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)). Gains: may include boundaries. Costs: licence and authority questions; a Product Owner decision under [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md).
- The answer records propose G1 with the Data Steward confirming authority; this record does not choose for the Data Steward.

**Language labelling ([Q239](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q239), [Q242](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q242)).**

- Option L1: keep sibling fields and add optional script or language metadata to returned text. Additive and cheap; does not fix mislabelled source fields, only reports them.
- Option L2: a canonical multilingual value model (a names object per entity). Stronger for registry entities; more curation.
- Option L3: server-side translation. Not proposed: it would put generated text into results, which the product boundary proposal excludes ([ADR-0001](ADR-0001-product-boundary-and-operating-modes.md)).

**Cross-script matching ([Q240](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q240), [Q241](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q241)).**

- Option M1: close the normalisation gaps in `fold`, replace substring fallback with code-based resolution, and return ambiguity as typed candidates with an explicit match kind. Proposed in the records.
- Option M2: fuzzy or edit-distance matching. Not proposed: high false-merge risk.

**Institutional vocabulary ([Q245](../audit-2026-12/04-canonical-data-model-and-semantic-interoperability.md#q245)).**

- Ship a small sourced bilingual vocabulary keyed to registry identifiers, or defer. The records propose deferring until the registry inventory exists.

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Data Steward, with the Product Owner deciding the language and query policy:

1. The Data Steward decides the authoritative, versioned source for administrative geography and for any other reference registry, after a dated inventory of candidate registries ([#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#223](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/223)). The answer records recommend option G1; the decision and its legal review are the owner's.
2. The Product Owner adopts a preserve-source language policy: source text is never rewritten, returned text may carry optional script or language labels (option L1), and cross-language querying stays with the client model, with zero-result answers hinting at the other language ([#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126)).
3. Matching follows option M1: code-based place resolution with match kinds and a no-false-merge test set; the normalisation policy is written and the gaps in `fold` are closed with failing-first tests ([#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229)).
4. Identity over time is represented by validity dates and replacement links in the gazetteer, not by silent updates ([#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228)).
5. The bilingual institutional, legal-form, procurement and budget vocabulary is deferred until the registry inventory exists; the Data Steward decides its scope then ([#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125)).
6. Numbers, dates, currency and units follow the representation contract in [ADR-0002](ADR-0002-canonical-data-model-and-semantic-layer.md) ([#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196)).

Rationale: the code already refuses to guess for governorates; this record extends that stance to every place and to language labels, and adds the missing piece, an authoritative, dated key.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Geography authority: Option G1.** The governorate list is seeded from the national statistics institute (INS) region dimension, which the repository already records. That dimension gives, for each of the 24 governorates, the institute key and an ISO 3166-2:TN code (`fixtures/ins/dimension_regions.xml:1`). The key and the ISO code differ for 17 of the 24 (checked against the fixture), so a result names which system a code belongs to. Both are exposed as separate fields, `ins_code` and `iso_code`. For Sfax they are `34` and `TN-61`; for Tunis, `11` and `TN-11`. Options G2 and G3 are not adopted.
2. **Levels in scope.** Governorates only. Delegations stay as the Interior ministry publishes them, with both figures and the disagreement list kept (`crates/tn-html-crawl/src/divisions.rs:924-935`); no figure is called current. Sectors, municipalities and boundaries are not modelled in v1.
3. **Entry fields and change over time.** Each entry carries authority, edition date, validity start and end, and a replaced-by link. A validity date that has not been established is stored as "not established", never filled in. The edition date is the institute's own date for the dimension, not our copy date. Changes are new entries with links, not edits in place.
4. **Update and approval.** The owner approves any change to the gazetteer. It is re-read against the institute's dimension at each release. There is no automatic refresh.
5. **Language: Option L1.** Source text is never rewritten. Fields named for a language (`title_ar`, `notes_ar`) get an optional sibling label named after the field plus `_script` (for example `title_ar_script`). It is computed from the letters of the returned string and takes one of four values: `arabic` (only Arabic letters: U+0600 to U+06FF and the presentation forms U+FB50 to U+FDFF and U+FE70 to U+FEFF), `latin` (only Latin letters: ASCII letters and U+00C0 to U+024F), `mixed` (both) or `other` (neither). The label states the script, not the language. An `_ar` field with no Arabic letters also gets a caveat naming the field. The field's text is kept as published. Option L2 waits for the gazetteer; Option L3 is excluded.
6. **Cross-language querying.** The calling model translates; the server does not. When a free-text search returns no rows, the result carries a caveat that says the catalogues are in French and Arabic. If the query contains Arabic letters, the caveat suggests French. Otherwise it suggests French and Arabic, and says an English query must be translated first. No dictionary, glossary or synonym list is built.
7. **Matching: Option M1.** Place names resolve through the gazetteer code. Match kinds are `code`, `name`, `alias`, `words`, `ambiguous` and `none`. `words` means every word of the needle appears as a whole word in the text; it is labelled. Containment inside a word never matches, so "Tunisie" does not match "Tunis". Option M2 is not built. A must-not-match test set ships with the change. `fold` gaps (decomposed accents, non-breaking space, the gaf letter) are closed with failing-first tests. The gaf `ڨ` (U+06A8) folds to `ق` (U+0642) inside `fold`, recorded as a lossy merge, so `ڨابس` resolves to Gabès.
8. **Other registries and vocabulary.** None is adopted. Any adoption needs a recorded decision after the dated inventory (#223). The bilingual institutional, legal-form, procurement and budget vocabulary stays deferred.

What stays open:

- The ISO codes come from the institute's own attribute. They have not been compared with the ISO maintenance agency's list, which was not reachable. The institute's 2012 classification text has not been read in this decision; the match with it rests on the recorded dimension.
- The legally current delegation count (264 or 274) is not established and needs qualified legal review.
- Validity start dates of governorates, municipalities and boundaries.
- The licence or stated terms of the institute's data: record them verbatim where read, with no legal reading, before the gazetteer file is committed (#224).
- An Arabic reviewer for the Arabic names is not assigned. Only the owner can assign one.
- Cross-language recall was not measured, so no recall target is set.

Status: ACCEPTED IN PART. Accepted except the verification of the geography codes against the authorities' own publications, the legally current delegation count, and the adoption of any registry beyond the 24 governorates, which wait on #223 and qualified legal review.

## Consequences and trade-offs

Positive:

- Statistics, Interior and catalogue results become joinable on codes.
- Silent non-matches from decomposed accents or the gaf letter stop; false matches from substring containment stop.
- Callers can tell when a field's language differs from its name.

Negative:

- The gazetteer is a maintained asset with drift risk and needs an Arabic-capable reviewer.
- Some searches that match today by substring will stop matching until aliases are curated.
- The 2012 seed is old; later changes must be sourced and reviewed, and some current counts may remain "not established".

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-common` (`fold`, governorates), `crates/tn-ins-client` (region elements), `crates/tn-html-crawl` (division join, Interior search), `crates/tn-ckan-server` (governorate filter on catalogue search).
- Contracts: place fields in results; new optional code and language fields; a new caveat or result kind for ambiguous matches.
- Data domains: administrative geography, institution names, catalogue text in Arabic and French.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Tunisia-specific: two governorate code systems exist and differ; the gazetteer must carry both and say which a result uses. Counts of delegations and sectors differ by vintage and source; results should state the edition rather than assert a current legal count.
- Privacy: some identifiers (for example a tax identifier of a natural person) may be personal data; any registry handling needs the review in [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md).
- Compatibility: added code and language fields are minor changes; changing match behaviour of an existing argument is a semantic change that [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) proposes to classify explicitly.
- Performance: the gazetteer is small reference data held in memory; no figures are claimed.

## Validation

- A must-not-match test set (including "Tunisie" against "Tunis") and a must-match set across scripts and spellings pass.
- Every gazetteer entry carries authority, edition date and validity dates, checked by a test.
- Statistics and Interior results for the same governorate carry the same code.
- A localized fixture corpus covers decomposed accents, non-breaking spaces, the gaf letter and Arabic-Indic digits ([#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232)).

## Review this decision when

- The statistics institute or the Interior ministry publishes a newer classification or delegation list.
- A boundary dataset with a confirmed licence becomes available.
- Users report cross-language zero-result answers that the hint does not resolve.
- An Arabic reviewer is assigned or leaves.

## Related work

- Gaps: [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#126](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/126), [#125](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/125), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#223](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/223), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228), [#229](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/229), [#224](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/224), [#228](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/228), [#196](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/196), [#232](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/232).
- Risks: [R-10](../audit-2026-12/architecture-risk-register.md#r-10), [R-12](../audit-2026-12/architecture-risk-register.md#r-12), [R-11](../audit-2026-12/architecture-risk-register.md#r-11).
- Code review and debt: [CR-041](../audit-2026-12/code-review.md#cr-041), [CR-132](../audit-2026-12/code-review.md#cr-132), [TD-096](../audit-2026-12/tech-debt-register.md#td-096).
- Existing issues: [#63](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/63), [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#81](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/81), [#82](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/82).
- Related records: [ADR-0002](ADR-0002-canonical-data-model-and-semantic-layer.md), [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md).

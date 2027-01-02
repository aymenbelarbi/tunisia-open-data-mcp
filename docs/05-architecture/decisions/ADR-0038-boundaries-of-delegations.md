# ADR-0038: The outlines of delegations come from the World Bank, and answers say so

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2027-01-01 |
| Decided | 2027-01-01. The owner approved the plan for geographic sources and told the AI agent working on this repository to implement all of it without waiting for them. The agent decided; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | Q057 of the audit of 2026-12-12, for boundaries |
| Decision issue | [#680](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/680), [#731](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/731) |

![For governorates and delegations the outlines are the World Bank's, matched to the census codes of the statistics institute. For sectors and municipalities there is none: no set with usable terms covers the country.](../../assets/diagrams/adr-0038-which-outline.svg)

## Context and problem

To say which delegation holds a point, outlines are needed. No Tunisian body publishes a national set below the
governorate with terms of reuse. The files on the official catalogues cover governorates, constituencies and single
towns.

## Decision drivers

- Outlines have to match the 279 delegations of the census ([ADR-0031](ADR-0031-administrative-levels-and-editions.md)).
- Terms have to allow a copy in an open-source program.
- A reader must not take a drawing by an international body for the official limit.

## Options considered

| Set | What it has | Taken |
|---|---|---|
| A. World Bank Global Administrative Divisions | 279 delegations and 24 governorates, 38,728 corners, service data of 2026-08-28, CC BY 4.0 | **yes** |
| B. FAO Global Administrative Unit Layers 2025 | the same 279, 144,462 corners, CC BY 4.0 with a reservation for data of third parties | no: the reservation applies to Tunisia |
| C. OpenStreetMap | 264 delegations at most, edited by anyone, ODbL | no: older list, and its share-alike clause is a question for a lawyer |
| D. Official catalogue files | governorates, in four files that differ | no for answers; used as a comparison |
| E. Sets whose terms limit the use, or that need an account | counted in the evidence document, not named | no |

## Decision

| Level | Set | Edition stated |
|---|---|---|
| Governorate | A, joined from its delegations | as for the delegation |
| Delegation | A | "service data of 2026-08-28; 279 delegations, the list of the 2024 census" |
| Sector | none | |
| Municipality | none | |

1. **Class.** The set is `external` and a `derived_product`: an international body made it from other data
   ([ADR-0035](ADR-0035-several-sources-in-one-answer.md)). `publisher_kind` is `international_body`.
2. **Codes are the institute's.** Each outline is tied to its census code by name within its governorate. All 279 have a
   partner. The joined table is in `crates/tn-geo/data/boundary-names.tsv`.
3. **Words.** An answer says "according to the World Bank's outlines". It never says "official boundary", "current" or
   "geocode".
4. **No outline is returned.** The tool gives codes, names and distances to the border.
5. **Terms shown:** "World Bank Global Administrative Divisions, CC BY 4.0", with the note of the publisher that the
   boundaries are for illustration and do not express an opinion on any territory.
6. **The set draws the 279 delegations of the census of 2024,** so none of them lacks an outline. If a later decree
   creates one, answers in that governorate name it as not drawn.

**What stays open.** The World Bank does not say where its Tunisian outlines come from. Their unit codes equal those of
another international set whose terms limit the use. Whether the licence the World Bank gives holds for Tunisia is a
question for a lawyer, in the register of owner actions. If the answer is no, the file is removed in the next release and
`find_containing_areas` with it.

Other classes of source that no Tunisian body publishes were decided together:

| Class | Decision | Reopened when |
|---|---|---|
| Boundaries by an international body, open terms | admitted: this record | |
| Grids and layers by international bodies and space agencies, open terms | admitted for reading at run time, one row each in the list of sources | |
| Features edited by volunteers | deferred | a question needs them and a lawyer has read the share-alike clause |
| Sets whose terms forbid reuse, or ask for an account | refused | the terms change |
| Hosted services that find addresses or routes | refused | never ([ADR-0030](ADR-0030-geographic-questions.md)) |

## Consequences and trade-offs

- The outlines are simplified. Within a kilometre of a border the answer lists every delegation concerned
  ([ADR-0034](ADR-0034-distance-extent-and-borders.md)).
- The program carries 0.4 MB of outlines.

## Review this decision when

- the statistics institute or the mapping office publishes its outlines;
- the World Bank publishes a new edition;
- the lawyer answers.

## Related work

- It amends decision 2 of [ADR-0003](ADR-0003-multilingual-text-and-tunisian-reference-data.md), which modelled no
  boundary, and applies [ADR-0024](ADR-0024-which-public-sources-are-admitted.md).
- [ADR-0027](ADR-0027-international-sources-link-or-read.md) links to a publisher that runs its own server. The World
  Bank's server had 16 tools on 2027-01-01 and none on boundaries, so the layer is read.

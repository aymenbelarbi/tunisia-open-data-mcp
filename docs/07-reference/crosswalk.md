# Crosswalk

Two institutions can use different words for what may be the same thing. The crosswalk says how such
words relate, and what a reader may conclude. The rule: never equate, always map.

![Two institutions use different words for what may be the same thing. Each pair gets one of five relations, which are exact, broader, narrower, related and not equivalent, with the evidence read. If the evidence settles it the entry is reviewed, otherwise it is unresolved. An answer keeps both values and says which relation holds.](../assets/diagrams/crosswalk-map.svg)

| Relation | Status |
|---|---|
| `exact`, `broader`, `narrower`, `related` or `not-equivalent` ([ADR-0002](../05-architecture/decisions/ADR-0002-canonical-data-model-and-semantic-layer.md) item 6) | `reviewed`: a maintainer read the evidence. `unresolved`: the evidence does not settle it |

No entry is a legal reading. Where a legal answer would settle one, it is left open for qualified review.

`tests/conformance/tests/glossary.rs` checks that each entry uses one of the five relations and
one of the two statuses, that its evidence exists, and that both terms are in
[`glossary.md`](glossary.md) as source-only terms.

| Term A | Source A | Term B | Source B | Relation | Evidence | Reviewer | Status |
|---|---|---|---|---|---|---|---|
| `Température` | agridata climate stations that label in French | `HC Air temperature` | agridata climate stations that label in English | related | `crates/tn-ckan-server/src/climate.rs` (module note: two firmware families, 27 distinct measurements measured 2026-08-03, no station records both) | repository maintainer (AI agent under the owner's delegation, 2026-12-19) | reviewed |
| `délégation` (listed) | Interior ministry dataset that lists delegations by name, 264 | `délégation` (counted) | Interior ministry dataset that counts delegations, 274 | related | `crates/tn-html-crawl/fixtures/interieur-delegations-listed-2026-08-17.html`, `crates/tn-html-crawl/fixtures/interieur-delegations-counted-2026-08-17.html`, `crates/tn-geo/data/divisions-notes.tsv` (the decrees between the two) | repository maintainer (AI agent under the owner's delegation, 2027-01-02) | reviewed |

## Notes on the entries

### Température and HC Air temperature

Both terms name an air-temperature series, from stations with different firmware. The relation
is `related` and not `exact` because the repository holds no statement from the data's owner
that the sensors, averaging or units agree. A caller who asks for one name at a station that
records the other gets a named question back, and never the other series.

### The two delegation datasets

Both name the same kind of unit, at two dates. The list of 264 is the state at the end of 2012, and 274 is the state
between decree 2017-822 and decree 2020-367 ([gazetteer](gazetteer.md#why-the-counts-of-delegations-differ)). The
relation is `related` and not `exact`, because neither dataset states its date. The division join reports both and
chooses neither. Which count is legally in force is not settled here: a qualified reviewer has to say it
([OA-11](../01-program/OWNER-ACTIONS.md#oa-11-qualified-review-of-the-legally-current-delegation-count)).

## Codes: what joins with what

The rule is the same for codes. Two lists join only where a file in the repository shows that the codes are the same
or pairs them one by one. Every row below starts from the code of the census of 2024.

| Other list | Its code | How it joins | Shown by |
|---|---|---|---|
| ISO 3166-2, governorates | `TN-61` | through the gazetteer, 24 pairs. The digits are not the institute's: `TN-31` is Béja and `31` is Sousse | `crates/tn-mcp-common/data/gazetteer-governorates.tsv` |
| Statistics institute's data portal, governorates and delegations | `31`, `3154` | directly. All 24 and all 264 are census codes. The 15 delegations created since 2015 are missing | `fixtures/ins/dimension_regions.xml` |
| The same portal, sectors | eight digits, such as `27679359` | does not join. No code is in both lists, and nobody has paired the names | the same file |
| World Bank outlines, delegations | `TUN019015` | through a table of 279 pairs, made by governorate and name on 2027-01-01 and read by a person. Seven are spelled far from the census, and the head of the file names them | `crates/tn-geo/data/boundary-names.tsv` |
| Interior ministry, all levels | none, names only | by name inside a governorate. 2,082 of its 2,085 sectors are in the census ([the other three](gazetteer.md#why-the-counts-of-sectors-differ)) | `tests/conformance/tests/gazetteer_drift.rs` |
| Ministry in charge of local affairs, municipalities | `3111` | does not join. The first two digits are the governorate. The rest is a municipality, which is another kind of unit | [`GEO-RECON-2027-01.md`](GEO-RECON-2027-01.md#municipalities) |

A delegation created since 2015 took its area from an older one. A figure published for the 264 therefore covers more
ground for the older delegation than a figure published for the 279. Both carry the same code, so a comparison over time
has to add the new delegation to the one it came from. `find_administrative_areas` says which one that is, in `created`.

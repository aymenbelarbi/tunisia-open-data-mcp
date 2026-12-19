# Crosswalk

Where two institutions use different words for what may be the same thing, this file records how
the words relate. The rule is: never equate, always map. A relation never merges two values in an
answer; it says what a reader may and may not conclude, and the evidence for it.

Five relations are used (ADR-0002 item 6): `exact`, `broader`, `narrower`, `related`,
`not-equivalent`. A status is `reviewed` (a maintainer read the evidence) or `unresolved` (the
evidence does not settle it). Nothing here is a legal reading: where a legal answer would settle an
entry, the entry says it is left open for qualified review.

`tests/conformance/tests/glossary.rs` checks that each entry uses one of the five relations and one
of the two statuses, that its evidence exists, and that both terms are in
[`glossary.md`](glossary.md) as source-only terms.

| Term A | Source A | Term B | Source B | Relation | Evidence | Reviewer | Status |
|---|---|---|---|---|---|---|---|
| `Température` | agridata climate stations that label in French | `HC Air temperature` | agridata climate stations that label in English | related | `crates/tn-ckan-server/src/climate.rs` (module note: two firmware families, 27 distinct measurements measured 2026-08-03, no station records both) | repository maintainer (AI agent under the owner's delegation, 2026-12-19) | reviewed |
| `délégation` (listed) | Interior ministry dataset that lists delegations by name, 264 | `délégation` (counted) | Interior ministry dataset that counts delegations, 274 | related | `crates/tn-html-crawl/fixtures/interieur-delegations-listed-2026-08-17.html`, `crates/tn-html-crawl/fixtures/interieur-delegations-counted-2026-08-17.html` | repository maintainer (AI agent under the owner's delegation, 2026-12-19) | unresolved |

## Notes on the entries

- **Température and HC Air temperature.** Both name an air-temperature series, from stations
  with different firmware. They are `related` and not `exact`: the repository holds no
  statement from the data's owner that the sensors, averaging or units agree. A caller who asks
  for one name at a station that records the other gets a named question back, not the other series.
- **The two delegation datasets.** The Interior portal publishes one dataset that lists
  delegations by name (264) and one that counts them (274). The division join reports the
  disagreement beside both and chooses neither. Which figure is the current legal count needs the
  decrees, which were not found; it is left to qualified legal review (ADR-0002, "What stays open").

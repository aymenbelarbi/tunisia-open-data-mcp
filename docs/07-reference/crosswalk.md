# Crosswalk

The crosswalk records how two institutions' words relate when they use different terms for what
may be the same thing. The rule is: never equate, always map. A relation never merges two values
in an answer. It says what a reader may and may not conclude, and gives the evidence.

Each entry uses one of five relations (ADR-0002 item 6): `exact`, `broader`, `narrower`,
`related`, `not-equivalent`. Its status is `reviewed` when a maintainer read the evidence, or
`unresolved` when the evidence does not settle it. No entry is a legal reading: where a legal
answer would settle an entry, the entry says it is left open for qualified review.

`tests/conformance/tests/glossary.rs` checks that each entry uses one of the five relations and
one of the two statuses, that its evidence exists, and that both terms are in
[`glossary.md`](glossary.md) as source-only terms.

| Term A | Source A | Term B | Source B | Relation | Evidence | Reviewer | Status |
|---|---|---|---|---|---|---|---|
| `Température` | agridata climate stations that label in French | `HC Air temperature` | agridata climate stations that label in English | related | `crates/tn-ckan-server/src/climate.rs` (module note: two firmware families, 27 distinct measurements measured 2026-08-03, no station records both) | repository maintainer (AI agent under the owner's delegation, 2026-12-19) | reviewed |
| `délégation` (listed) | Interior ministry dataset that lists delegations by name, 264 | `délégation` (counted) | Interior ministry dataset that counts delegations, 274 | related | `crates/tn-html-crawl/fixtures/interieur-delegations-listed-2026-08-17.html`, `crates/tn-html-crawl/fixtures/interieur-delegations-counted-2026-08-17.html` | repository maintainer (AI agent under the owner's delegation, 2026-12-19) | unresolved |

## Notes on the entries

### Température and HC Air temperature

Both terms name an air-temperature series, from stations with different firmware. The relation
is `related` and not `exact` because the repository holds no statement from the data's owner
that the sensors, averaging or units agree. A caller who asks for one name at a station that
records the other gets a named question back, and never the other series.

### The two delegation datasets

The Interior portal publishes one dataset that lists delegations by name (264) and one that
counts them (274). The division join reports the disagreement beside both and chooses neither.
Which figure is the current legal count depends on the decrees, which were not found. The
question is left to qualified legal review (ADR-0002, "What stays open").

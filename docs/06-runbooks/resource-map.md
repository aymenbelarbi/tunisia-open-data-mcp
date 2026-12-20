# Resource Map Workflow

## Purpose
This document defines how resource maps and column mappings should be created and maintained.

## When resource maps are needed
A map is needed where a tool reads a fixed set of resources and must name their columns.
Two exist: MCP-04 (`transport.toml`) and MCP-05 (`openculture.toml`), in
`crates/tn-ckan-server/resources/`. MCP-02 has none, because its 309 distinct table schemas
cannot be mapped honestly and its tools find tables instead (`crates/tn-ckan-server/src/agri.rs`).
MCP-08's portal is parked.

## Workflow
1. Discover candidate datasets.
2. Confirm resource IDs.
3. Inspect schemas.
4. Map raw fields to normalized fields.
5. Commit the map as `crates/tn-ckan-server/resources/<portal>.toml`.
6. Add tests for the mapping.
7. Revalidate when upstream schemas drift.
8. Date each passing revalidation: `scripts/stamp-resource-map.sh <portal>` runs the
   portal's `resource_map_live` test and, only if every pinned resource answered with
   its mapped columns, sets the map's `validated` date. Commit it. Every answer from the
   map returns that date as `map_validated_at`, and past 30 days says how old it is.

## Rules
- Never guess field names in production code.
- Keep raw names and normalized names visible in the mapping file.
- Fail clearly when a mapped resource disappears.
- Keep the mapping file small and reviewable.

## Implementation — openculture, 2026-08-03

The first map through this workflow, and it changed what step 4 can mean.

**Steps 1–3** ran as `crates/tn-ckan-server/tests/openculture_survey.rs`: every
queryable resource behind the culture search terms, with its live
`datastore_search` field list. Recorded in
`fixtures/ckan/openculture_datastore_schemas.json`.

**Step 4 could not be a plain table.** 87 resources returned 87 different
schemas. Latitude is spelled `Latitude`, `Lattitude`, `lattitude` and `Y`; names
carry the portal's own typos (`Non` for `Nom`, `musse` for `musee`); two
resources of the *same dataset* disagree. So the mapping is two layers:

- `crates/tn-ckan-server/resources/openculture.toml` — **the source of truth**.
  Pins nine resources with raw and normalised names side by side, per the rules
  below. Nine of eighty-seven, because the rest are aggregate tables that name
  no entity and carry no coordinates.
- `crates/tn-ckan-server/src/columns.rs` — **the validator**. When a pinned
  column stops existing it inspects the live schema and reports what the column
  probably became, turning "the mapping broke" into "`Lattitude` is now
  `Latitude`".

The file is authoritative and the resolver never overrides it. Resolving at run
time instead would have made the mapping invisible to review, with no diff when
the portal changed.

**Step 6** is the tests in `crates/tn-ckan-server/src/resource_map.rs`, including that every mapped
column exists in the recorded survey, that a vanished resource reports *missing*
rather than an empty list, and that a renamed column reports its likely
replacement.

**Step 7** is `crates/tn-ckan-server/tests/resource_map_live.rs`, which checks
the committed map against the portal. Last run: 9 of 9 intact on 2026-12-11, stamped
as the map's `validated` date by step 8. Transport's map stays at 2026-10-05, the last
week its portal answered: the script refuses to stamp a run that could not check.

### One rule learned here

An unreachable portal is not drift. This portal returned HTTP 503 for several
minutes mid-survey and recovered unaided, so revalidation reports and skips
rather than failing — otherwise the check cries wolf and gets ignored, which
costs more than the drift it was meant to catch.

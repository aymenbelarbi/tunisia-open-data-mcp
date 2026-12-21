# Resource map workflow

This runbook is for a contributor who creates or maintains a resource map: a committed file
that pins a fixed set of portal resources and names their columns. It gives the steps, the
rules a map must keep, and the record of how the openculture map was built.

## When a program needs a resource map

A map is needed where a tool reads a fixed set of resources and must name their columns. Two
exist, in `crates/tn-ckan-server/resources/`: MCP-04 (`transport.toml`) and MCP-05
(`openculture.toml`). MCP-02 has none, because its 309 distinct table schemas cannot be mapped
honestly and its tools find tables instead (`crates/tn-ckan-server/src/agri.rs`). MCP-08's
portal is parked.

## The steps

![To build a map: discover candidate datasets, confirm the resource ids, inspect the schemas, map the raw fields to normalised fields, commit the map as a TOML file and add tests for the mapping. To keep it true: revalidate when an upstream schema drifts. The stamp script runs the live test and sets the map's validated date only if every pinned resource answered with its mapped columns; otherwise the date stays, and answers say how old it is once it is past 30 days.](../assets/diagrams/resource-map-steps.svg)

1. Discover candidate datasets.
2. Confirm resource IDs.
3. Inspect schemas.
4. Map raw fields to normalized fields.
5. Commit the map as `crates/tn-ckan-server/resources/<portal>.toml`.
6. Add tests for the mapping.
7. Revalidate when upstream schemas drift.
8. Date each passing revalidation. `scripts/stamp-resource-map.sh <portal>` runs the portal's
   `resource_map_live` test and sets the map's `validated` date only if every pinned
   resource answered with its mapped columns. Commit the result. Every answer from the map
   returns that date as `map_validated_at`, and past 30 days it says how old the date is.

## The rules a map keeps

- Never guess field names in production code.
- Keep raw names and normalized names visible in the mapping file.
- Fail clearly when a mapped resource disappears.
- Keep the mapping file small and reviewable.

## How the openculture map was built (2026-08-03)

Step 4 cannot be a plain table, and the openculture map shows why. Steps 1 to 3 ran as
`crates/tn-ckan-server/tests/openculture_survey.rs`: every queryable resource behind the
culture search terms, with its live `datastore_search` field list. The result is recorded in
`fixtures/ckan/openculture_datastore_schemas.json`.

The survey found 87 resources with 87 different schemas. Latitude is spelled `Latitude`,
`Lattitude`, `lattitude` and `Y`. Names carry the portal's own typos (`Non` for `Nom`, `musse`
for `musee`), and two resources of the same dataset disagree. So the mapping has two layers:

- `crates/tn-ckan-server/resources/openculture.toml` is the source of truth. It pins nine
  resources with raw and normalised names side by side, as the rules above require. It pins
  nine of eighty-seven because the rest are aggregate tables that name no entity and carry
  no coordinates.
- `crates/tn-ckan-server/src/columns.rs` is the validator. When a pinned column stops
  existing, it inspects the live schema and reports what the column probably became, so the
  report reads "`Lattitude` is now `Latitude`" and not "the mapping broke".

The file is authoritative and the resolver never overrides it. Resolving at run time instead
would make the mapping invisible to review, with no diff when the portal changed.

Step 6 is the tests in `crates/tn-ckan-server/src/resource_map.rs`. They include that every
mapped column exists in the recorded survey, that a vanished resource reports *missing*
rather than an empty list, and that a renamed column reports its likely replacement.

Step 7 is `crates/tn-ckan-server/tests/resource_map_live.rs`, which checks the committed map
against the portal. Its last run found 9 of 9 intact on 2026-12-21, and step 8 stamped that
date as the map's `validated` date. Transport's map stays at 2026-10-05, the last week its
portal answered, because the script refuses to stamp a run that could not check.

## An unreachable portal is not drift

During the survey the portal returned HTTP 503 for several minutes and recovered unaided. So
revalidation reports and skips when the portal is unreachable and does not fail. A check that
failed on every outage would cry wolf and be ignored, which costs more than the drift it was
meant to catch.

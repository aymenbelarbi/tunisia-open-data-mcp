# Resource map workflow

This runbook is for a contributor who creates or maintains a resource map: a committed file
that pins a fixed set of portal resources and names their columns. It gives the steps, the
rules a map must keep, and the record of how the openculture map was built. The places and zones
of the geography program have two tables of their own: [one for places](#a-layer-of-places) and
[one for grids](#a-layer-of-a-grid).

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

- `crates/tn-ckan-server/resources/openculture.toml` is the source of truth. It pinned nine
  resources with raw and normalised names side by side, as the rules above require. It pinned
  nine of eighty-seven because the rest are aggregate tables that name no entity and carry
  no coordinates. Two lists that the survey's search terms do not find, cultural centres and
  public libraries, were added on 2027-01-02.
- `crates/tn-ckan-server/src/columns.rs` is the validator. When a pinned column stops
  existing, it inspects the live schema and reports what the column probably became, so the
  report reads "`Lattitude` is now `Latitude`" and not "the mapping broke".

The file is authoritative and the resolver never overrides it. Resolving at run time instead
would make the mapping invisible to review, with no diff when the portal changed.

Step 6 is the tests in `crates/tn-ckan-server/src/resource_map.rs`. They include that every
mapped column exists in the recorded survey, that a vanished resource reports *missing*
rather than an empty list, and that a renamed column reports its likely replacement.

Step 7 is `crates/tn-ckan-server/tests/resource_map_live.rs`, which checks the committed map
against the portal. Its last run found 11 of 11 intact on 2027-01-02, and step 8 stamped that
date as the map's `validated` date. Transport's map stays at 2026-10-05, the last week its
portal answered, because the script refuses to stamp a run that could not check.

## A layer of places

`find_geographic_features` of `tn-geo-mcp` reads files and map services that
[`features.toml`](../../crates/tn-geo-server/resources/features.toml) describes, one entry for each. A new layer needs no
new code as long as it is a table with a latitude and a longitude, or a service that answers in GeoJSON.

![Six steps, each with the file it changes. Read the site's robots file and terms: a dated section in GEO-RECON. Ask the service or open the file once: a fixture in fixtures/geo. Describe the publisher: a row in sources.toml and one in the terms register. Describe the layer: a row in features.toml. Open the host: the allowlist, the rate, the retry and the certificate in tn-http. Count the positions: the quality report, and a dated copy if the publisher is often silent. After the first step a source that closes the address, needs an account or forbids reuse is not added.](../assets/diagrams/geo-add-a-layer.svg)

1. Read the site's robots file before anything else, then its terms. A source that closes the address, needs an account
   or a key, sits behind a robot check or forbids reuse is not added
   ([ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md)). Write what you read,
   with the day and the address, in a section of [GEO-RECON](../07-reference/GEO-RECON-2027-01.md).
2. Read the data once by hand. Note the columns as they are spelled, how many records there are, and which columns can
   name a person. Keep a cut of it in [`fixtures/geo/`](../../fixtures/geo/README.md): enough for one record of each kind.
3. Give the publisher a row in [`sources.toml`](../../crates/tn-geo/data/sources.toml) and an entry in
   `crates/tn-mcp-common/data/reuse-conditions.json`. "None stated" is an answer. Name the row in the website's own list and
   rebuild the pages ([how](../../CONTRIBUTING.md#the-website)): the build stops while a row is missing there.
4. Write the layer in `features.toml`. The head of the file says what each field is. Name in `details` only what a reader
   of the answer needs. Never name a column that holds a person, a telephone number or the account that edited a record.
   `limits` is one or two sentences that a reader of every answer should know.
5. For a new host, add it to the list, the pace, the retry and the certificate decision in `crates/tn-http`, and to
   `scripts/check-publisher-certificates.sh`. A host that several organisations share is opened for the path of one.
6. Count what can be used, and add the layer to
   [the quality report](../07-reference/GEO-LAYER-QUALITY-2027-01-02.md). If the publisher is often silent from abroad and
   its terms allow it, make a dated copy. Both read the publisher's file from disk:

   ```bash
   cargo run -p tn-geo-server --example layer_quality -- schools=gps_etablissements_scolaires.xls
   cargo run -p tn-geo-server --example record_layers -- 2026-12-25 schools=gps_etablissements_scolaires.xls
   ```

7. `get_geographic_evidence` may use the layer from now on, because its category is also an indicator. Run
   `cargo test -p tn-conformance --test geo_plans` and read the plans that changed: they show for which questions the new
   layer now comes first.

Then run `cargo test -p tn-geo-server`. It fails when a layer has no source, a source or a category has no layer, a column
of the table is not in the fixture, a host is not on the list, or a category costs more requests than its ceiling. The
list of categories in [the tool reference](../04-ops-reference/TOOL-REFERENCE.md) is checked too.

Look at a layer again when a portal is re-verified: compare `records` with the live count, and change it together with
`looked_on`. A column that disappears is named in the answer and in the log, as for a resource map.

## A layer of a grid

`read_grid_values` reads the cell at a point from files that
[`grids.toml`](../../crates/tn-geo-server/resources/grids.toml) describes. A new layer needs no new code when its file is a
TIFF with rows and columns along a known projection, uncompressed or packed with Deflate or LZW. Anything else is refused by
name, and the head of `crates/tn-geo-grid/src/lib.rs` lists what is read.

1. Read the robots file of the host and the terms of the data, as in step 1 for a layer of places. Terms that forbid robots
   close a source even when its robots file is open.
2. Look at the file with `gdalinfo`: size, cell, projection, compression, the value for "no data", scale, and whether the
   coordinates are those of corners or centres. Check that the host answers a request for a part with 206.
3. Give the publisher a row in [`sources.toml`](../../crates/tn-geo/data/sources.toml) with `read = "grid"`, and an entry in
   `crates/tn-mcp-common/data/reuse-conditions.json`. Then the website, as in step 3 for a layer of places.
4. Write the layer in `grids.toml`. The head of the file says what each field is. Copy units, classes and limits from the
   publisher's page and not from memory. Write `no_data` or `scale` only when the file does not state it.
5. Open a new host in `crates/tn-http`: the list, the pace, the retry and the certificate decision, and
   `scripts/check-publisher-certificates.sh`.
6. Compare with GDAL at the eight places. Python needs `rasterio`:

   ```bash
   cargo run --release -p tn-geo-server --example grid_values > ours.txt
   python3 scripts/check-grids.py ours.txt > compared.tsv
   ```

   When the numbers are equal, keep the parts for the tests. `WORK` is an empty folder outside the repository, and the
   last command needs `imagecodecs` too:

   ```bash
   python3 scripts/record-grid-parts.py serve WORK &
   VIA=http://127.0.0.1:9000 cargo run -p tn-geo-server --example grid_values > WORK/values.txt
   python3 scripts/record-grid-parts.py keep WORK
   ```

   Put `compared.tsv` in `fixtures/geo/grid-parts/`.

7. Put the new lines in [the report](../07-reference/GEO-GRID-CHECK-2027-01-02.md) and the layer in
   [the tool reference](../04-ops-reference/TOOL-REFERENCE.md#the-grids).

8. For a number that answers a question of `get_geographic_evidence`, name the indicator in `serves`. Run
   `cargo test -p tn-conformance --test geo_plans` and read the plans that changed, as in step 7 for a layer of places.

`cargo test -p tn-geo-server` fails when a layer has no source, a unit or a legend is missing, an address is not on the list
of hosts, a layer was not compared or the report lacks it. Look again when a publisher brings out a new edition: a file
with the year or the version in its name needs a new address and a new comparison.

## An unreachable portal is not drift

During the survey the portal returned HTTP 503 for several minutes and recovered unaided. So
revalidation reports and skips when the portal is unreachable and does not fail. A check that
failed on every outage would cry wolf and be ignored, which costs more than the drift it was
meant to catch.

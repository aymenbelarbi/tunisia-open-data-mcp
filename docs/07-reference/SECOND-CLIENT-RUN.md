# Second client run

One MCP client from another implementation than the servers', run against the real binary.
Every client in the conformance suites is `rmcp`, the SDK the servers are built on, so a
defect both halves share cannot show there. This page records what the TypeScript SDK did.
It is evidence about an SDK, not about a client product: it does not back the "Tested."
label in [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#clients), which needs a row in
the [client verification log](CLIENT-VERIFICATION.md).

## What is run

`tests/second-client/run.mjs`, with `@modelcontextprotocol/sdk` **1.32.3** (pinned in
`tests/second-client/package.json` and `package-lock.json`) on Node 22. For `tn-opendata-mcp`
over stdio and over the Streamable HTTP edge (a random port, a throwaway bearer token) it
performs `initialize`, `tools/list`, and one `tools/call` of `list_portals`, which needs no
portal to answer. It also fails if a listed tool is not annotated `readOnlyHint: true`.

No packet leaves the machine. The binary is started with every proxy variable pointing at a
local socket that accepts connections and answers nothing, the arrangement of
`servers/tn-opendata-mcp/tests/first_response.rs`, so each portal is as unreachable as a
blackholed host.

```sh
cargo build -p tn-opendata-mcp
cd tests/second-client
npm ci
node run.mjs ../../target/debug/tn-opendata-mcp     # exit 0 when both transports complete
```

`npm ci` leaves `tests/second-client/node_modules/` (ignored by git); delete it before running
`./scripts/check-docs.sh`, which would read the packages' own READMEs.

It needs Node 22 and the npm registry, which is why it is not part of `cargo test` or of
`./scripts/ci-local.sh`. **It is a pre-release step**, to be run by whoever cuts a release and
after an SDK upgrade on either side. The owner has not been asked whether it should join the
CI gate; until then it stays opt-in, and no gate depends on it.

## Recorded run, 2026-12-19

Build of the commit that added `tests/second-client/`, Linux, Node 22.23.5, exit status 0.
Standard output:

```text
stdio initialize: server tn-opendata-mcp 1.5.0, capabilities {"tools":{}}
stdio tools/list: 20 tools: fetch, find_agricultural_cooperatives, find_crop_production_data, find_cultural_events, find_cultural_sites, find_taxi_lines, find_transport_stops, find_water_resource_data, get_climate_observations, get_dataset_metadata, get_resource_schema, list_climate_stations, list_organizations, list_portals, list_themes, query_tabular_dataset, read_pdf_resource, read_tabular_resource, search, search_tunisian_open_data
stdio tools/call list_portals: 3461 characters of text, 4 portals in structuredContent
http initialize: server tn-opendata-mcp 1.5.0, capabilities {"tools":{}}
http tools/list: 20 tools: fetch, find_agricultural_cooperatives, find_crop_production_data, find_cultural_events, find_cultural_sites, find_taxi_lines, find_transport_stops, find_water_resource_data, get_climate_observations, get_dataset_metadata, get_resource_schema, list_climate_stations, list_organizations, list_portals, list_themes, query_tabular_dataset, read_pdf_resource, read_tabular_resource, search, search_tunisian_open_data
http tools/call list_portals: 4171 characters of text, 4 portals in structuredContent
OK: both transports completed initialize, tools/list and tools/call
```

## What the run found

The TypeScript SDK completed all three steps on both transports. It printed, on standard
error, 224 lines of the form `unknown format "uint" ignored in schema at path ...`
(`uint`, `uint32` and `uint64`: 116, 60 and 48 times): its schema validator does not know the
integer formats the servers' output schemas carry on counts and offsets. The warning is
harmless, since the format is ignored and the call is not refused, but a client that treats
unknown formats as errors would refuse those results. Dropping the formats from the output
schemas would change the tool contract and is not done here.

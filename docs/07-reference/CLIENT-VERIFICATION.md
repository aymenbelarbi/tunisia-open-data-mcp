# Client verification log

Which MCP clients were run against these servers, when, and what was seen? This log is the evidence behind
the word "Tested." in the [client table](../01-program/COMPATIBILITY.md#clients).

![Someone runs the client product against a server. If a dated row with its transcript is written in this log and the row is from the release being shipped, the client table says Tested. Otherwise it says Expected to work or Not verified. A row is never written from a vendor's documentation or from memory.](../assets/diagrams/tested-label.svg)

**State on 2026-12-21: one client product has been run, Claude Code, by the agent that maintains this
repository. Every other client below is not verified.** The conformance suites check what a client is sent
(`client_portability.rs`, `client_simulation.rs`) and run no product. Menu paths and the
`claude mcp add` flags in the examples come from the vendors' documentation and were not run.

## Who records a run

The owner, or any contributor who runs the product
([ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md), decision 8),
signs the row. The maintaining agent's row names the script that made the run, so that anyone can repeat it.

## What a row holds

| Column | Meaning |
|---|---|
| Date | The day of the run, `YYYY-MM-DD` |
| Client and version | The product and the version string it shows |
| Operating system | Name and version |
| Transport | `stdio` or `Streamable HTTP` |
| Server commit | The `git rev-parse HEAD` of the build that was run, or the release archive name |
| Separate `search` and `fetch` | With two family servers installed together: whether the client showed both servers' `search` and `fetch` as separate tools, or collapsed them. "Not tried" if only one server was installed |
| Transcript | The `list_portals` answer and one deliberately failing call (an unknown `portal`), pasted or linked, with every token and header removed |
| Run by | Who ran it |

A transcript never contains a token, a header value or a private path.

## How old a row may be

A release that changes the tool surface or the transport code needs a new row. **The owner has not set how
many days a row stays valid.** Until then, "Tested." needs a row from the release being shipped: a run of
its archive, or of the commit it was cut from.

## Clients

One section per client folder under [`examples/`](../../examples/). The headings are the
folder names; `tests/conformance/tests/client_verification.rs` reads them.

### claude-desktop

Claude Desktop, stdio. Configuration: [`examples/claude-desktop/`](../../examples/claude-desktop/).

**Not verified.** No run recorded (2026-12-19).

| Date | Client and version | Operating system | Transport | Server commit | Separate `search` and `fetch` | Transcript | Run by |
|---|---|---|---|---|---|---|---|

### claude-code

Claude Code, stdio. Configuration: [`examples/claude-code/`](../../examples/claude-code/).

One run is recorded. `scripts/assistant-session.sh` made it. The script starts the client
with a configuration file that names `tn-opendata-mcp` and `tn-ins-mcp`, each inside
`unshare -rn` so that no portal is contacted. It asks the assistant to list the tools, to call `list_portals` and to
make one call that must fail. With no portal reachable, the run shows the connection, the
tool list and the designed failures. It shows no dataset.

| Date | Client and version | Operating system | Transport | Server commit | Separate `search` and `fetch` | Transcript | Run by |
|---|---|---|---|---|---|---|---|
| 2026-12-21 | Claude Code 2.1.353 | Ubuntu 24.04.5 LTS, x86_64 | stdio | `cf71c32`, release build for `x86_64-unknown-linux-musl` | Yes. `tn-opendata-mcp` and `tn-ins-mcp` were installed together, and each server's `search` and `fetch` reached the assistant under that server's name | [Transcript](#transcript-of-the-claude-code-run-2026-12-21) | The maintaining agent, with `scripts/assistant-session.sh` |

### cursor

Cursor, stdio. Configuration: [`examples/cursor/`](../../examples/cursor/).

**Not verified.** No run recorded (2026-12-19).

| Date | Client and version | Operating system | Transport | Server commit | Separate `search` and `fetch` | Transcript | Run by |
|---|---|---|---|---|---|---|---|

### generic-stdio

Any other client that starts a server over stdio. Configuration:
[`examples/generic-stdio/`](../../examples/generic-stdio/). A row names the actual product.

**Not verified.** No run recorded (2026-12-19).

| Date | Client and version | Operating system | Transport | Server commit | Separate `search` and `fetch` | Transcript | Run by |
|---|---|---|---|---|---|---|---|

### hosted

A hosted connector that sends the operator's bearer token, over Streamable HTTP.
Deployment: [`examples/hosted/`](../../examples/hosted/). A row names the actual product.

**Not verified.** No run recorded (2026-12-19).

| Date | Client and version | Operating system | Transport | Server commit | Separate `search` and `fetch` | Transcript | Run by |
|---|---|---|---|---|---|---|---|

## What no run covers yet

| Case | State |
|---|---|
| Installing from an MCP Bundle ([`BUNDLES.md`](../04-ops-reference/BUNDLES.md)) | No run. A bundle is checked by the official packaging tool and by starting the unpacked program. A run goes in the client's table with the bundle's file name as "Server commit" |
| The [table preview](../04-ops-reference/TABLE-PREVIEW.md) of `read_tabular_resource` | No run in a client. The page is checked in a headless browser against the MCP Apps SDK's own host code |
| Clients that need OAuth 2.1, that speak only HTTP+SSE, or that send no credential | Not v1 targets ([ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md), decision 8): no section, no row. A server in [OAuth mode](../04-ops-reference/DEPLOYMENT.md#oauth-mode) serves the first kind; none has been run against one |

## Transcript of the Claude Code run, 2026-12-21

The client connected to `tn-opendata-mcp` and `tn-ins-mcp` and listed every tool of each. It
printed no warning of its own. A run the same day against the 0.16.0 programs had printed 18,
one for each Rust number format in an output schema; the formats were removed (#477).

The call that must fail was `search_tunisian_open_data` with
`{"query": "eau", "portal": "atlantis"}`. It returned an error result:

```json
{"error":"invalid_arguments","message":"`search_tunisian_open_data` could not read its arguments: `atlantis` is not a value it accepts; it accepts `data-gov-tn`, `agridata`, `transport`, `openculture`","retryable":false,"suggestion":"It takes `datastore_only`, `format`, `limit`, `offset`, `organization`, `portal`, `query`, `spatial_level`, `spatial_name`, `tags`, `temporal_frequency`, `theme`."}
```

`list_portals` returned a success. The servers had no network, so every portal reads as not
available:

```json
{
  "caveats": [
    {
      "caveat": "partial_coverage",
      "detail": "3 of 4 portals did not answer when last checked (data-gov-tn, agridata, transport), so their datasets are not reachable until they do. Each is checked again every five minutes."
    },
    {
      "caveat": "partial_coverage",
      "detail": "1 of 4 portals are still being connected to (openculture); their capabilities are not known yet. A call to one waits up to ten seconds for it."
    }
  ],
  "data": [
    {
      "available": false,
      "base_url": "https://catalog.data.gov.tn",
      "bulk_export": false,
      "checked_at": 1797860735,
      "checked_at_utc": "2026-12-21T13:45:35Z",
      "dataset_count": 2946,
      "dataset_count_measured": "2026-12-11",
      "datastore_coverage": {
        "active": 192,
        "kind": "measured",
        "measured": "2026-08-17",
        "sampled": 5157
      },
      "datastore_coverage_note": "192 of 5157 resources measured in 2026-08-17 were DataStore-queryable (3.7%). Coverage is per-resource: always check `datastore_active` on the resource itself rather than assuming from this figure.",
      "datastore_installed": false,
      "id": "data-gov-tn",
      "notes": "The largest catalog, and it harvests the sector portals — so it usually holds a copy of what the others publish. Most resources are files (XLSX 1212, CSV 1203, XLS 492, PDF 419 on 2026-08-01) rather than queryable tables.",
      "plaintext_http": false,
      "reachability": "unavailable",
      "title": "Tunisian national open data catalog",
      "unavailable_reason": "transport failure contacting catalog.data.gov.tn after 5 attempt(s): error sending request for url (https://catalog.data.gov.tn/api/3/action/status_show): client error (Connect): tunnel error: failed to create underlying connection: tcp connect error: Network unreachable (os error 101)"
    },
    {
      "available": false,
      "base_url": "https://catalog.agridata.tn",
      "bulk_export": false,
      "checked_at": 1797860734,
      "checked_at_utc": "2026-12-21T13:45:34Z",
      "dataset_count": 1164,
      "dataset_count_measured": "2026-12-11",
      "datastore_coverage": {
        "active": 284,
        "kind": "measured",
        "measured": "2026-08",
        "sampled": 455
      },
      "datastore_coverage_note": "284 of 455 resources measured in 2026-08 were DataStore-queryable (62.4%). Coverage is per-resource: always check `datastore_active` on the resource itself rather than assuming from this figure.",
      "datastore_installed": false,
      "id": "agridata",
      "notes": "By far the best row-query coverage in the family. Climate station readings update hourly, and every value is typed as text upstream — including the numbers.",
      "plaintext_http": false,
      "reachability": "unavailable",
      "title": "Agriculture, water resources and fisheries",
      "unavailable_reason": "transport failure contacting catalog.agridata.tn after 5 attempt(s): error sending request for url (https://catalog.agridata.tn/api/3/action/status_show): client error (Connect): tunnel error: failed to create underlying connection: tcp connect error: Network unreachable (os error 101)"
    },
    {
      "available": false,
      "base_url": "https://catalogue-data.transport.tn",
      "bulk_export": false,
      "checked_at": 1797860734,
      "checked_at_utc": "2026-12-21T13:45:34Z",
      "dataset_count": 136,
      "dataset_count_measured": "2026-08-01",
      "datastore_coverage": {
        "kind": "unsampled"
      },
      "datastore_coverage_note": "DataStore coverage has not been measured for this portal. Check `datastore_active` per resource.",
      "datastore_installed": false,
      "id": "transport",
      "notes": "Small catalog with better-typed DataStore columns than agridata. Reports no CKAN version and has no DCAT bulk export, so capability detection matters here.",
      "plaintext_http": false,
      "reachability": "unavailable",
      "title": "Transport",
      "unavailable_reason": "transport failure contacting catalogue-data.transport.tn after 5 attempt(s): error sending request for url (https://catalogue-data.transport.tn/api/3/action/status_show): client error (Connect): tunnel error: failed to create underlying connection: tcp connect error: Network unreachable (os error 101)"
    },
    {
      "available": false,
      "base_url": "http://www.openculture.gov.tn",
      "bulk_export": false,
      "dataset_count": 328,
      "dataset_count_measured": "2026-12-11",
      "datastore_coverage": {
        "kind": "unsampled"
      },
      "datastore_coverage_note": "DataStore coverage has not been measured for this portal. Check `datastore_active` per resource.",
      "datastore_installed": false,
      "id": "openculture",
      "notes": "Serves no HTTPS at all — port 443 resets — so every request and response crosses the network unauthenticated. Results carry a plaintext-transport caveat.",
      "plaintext_http": true,
      "reachability": "connecting",
      "title": "Culture"
    }
  ],
  "source": {
    "portal": "tn-opendata-mcp",
    "retrieved_at": "2026-12-21T13:45:38Z",
    "terms": {
      "derived": false,
      "licence": null,
      "period_end": null,
      "period_start": null,
      "producer": null,
      "source_updated_at": null,
      "update_frequency": null
    }
  },
  "warnings": [
    "Coverage is incomplete: 3 of 4 portals did not answer when last checked (data-gov-tn, agridata, transport), so their datasets are not reachable until they do. Each is checked again every five minutes.",
    "Coverage is incomplete: 1 of 4 portals are still being connected to (openculture); their capabilities are not known yet. A call to one waits up to ten seconds for it."
  ]
}
```

What the assistant found unclear in this run and in the two before it is in #478, with what
was changed and what was left as it is.

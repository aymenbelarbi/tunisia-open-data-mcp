# Client verification log

This log answers which MCP client products were run against these servers, on which day, and
what was seen. It is the evidence behind the "Tested." label in the client table of
[`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md#clients). The label is allowed only
where a dated row below backs it; every other claim reads "Expected to work" or "Not
verified" ([`CONTRIBUTING.md`](../../CONTRIBUTING.md) requires it).

**State on 2026-12-19: no client product has been run against these servers from the
machine that keeps this repository, and no run has been recorded by anyone.** Every client
below is therefore not verified. The conformance suites check what a client is sent
(`client_portability.rs`, `client_simulation.rs`) and run no product. Menu paths
and the `claude mcp add` flags in the examples were written from the vendors' documentation
and were not run either.

## Who records a run

The owner, or any contributor who runs the product
([ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md),
decision 8). Add a row only for a run that happened, signed by the person who ran it. A row
is never written from documentation, from a vendor's claim or from memory.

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

A row backs "Tested." only while it is no older than the interval below, and a release that
changes the tool surface or the transport code needs a new row before the label stays.

**The owner has not set the interval.** Until the owner does, a "Tested." label is
justified only by a row from the release being shipped. Reconsider this paragraph when the
owner names a number of days.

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

**Not verified.** No run recorded (2026-12-20).

| Date | Client and version | Operating system | Transport | Server commit | Separate `search` and `fetch` | Transcript | Run by |
|---|---|---|---|---|---|---|---|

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

## Installing from a bundle

No run has installed a server from an MCP Bundle (`.mcpb`, see
[`BUNDLES.md`](../04-ops-reference/BUNDLES.md)). As of 2026-12-19 a bundle is checked by the
official packaging tool and by starting the program from the unpacked file, not in a client.
A run that installs from a bundle goes in the client's table like any other, with the
bundle's file name in the "Server commit" column.

## The table preview

No run has shown the [table preview](../04-ops-reference/TABLE-PREVIEW.md) of
`read_tabular_resource` in a client. As of 2026-12-19 the page is checked in a headless
browser against the MCP Apps SDK's own host code, not in an assistant. A run that shows it
goes in the client's table like any other, with what the client drew in the notes.

## Not targeted

Clients that need OAuth 2.1, clients that speak only HTTP+SSE and a hosted connector with no
credential are not v1 targets (ADR-0001, decision 8). They have no section and no row.

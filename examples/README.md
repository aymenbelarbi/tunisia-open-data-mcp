# Examples

Working client configuration and a prompt set for the flagship path.

## Five-minute quickstart

**1. Get a binary.** Building from source is the route that works today:

```sh
cargo build --release --bin tn-opendata-mcp
```

[Releases](https://github.com/aymenbelarbi/tn-gov-data-mcp/releases) is the other route
**once there is one to download** — at the time of writing the page is empty, because no
release has been published. If you are reading this file inside an unpacked archive, you
took that route and already have the binary beside it.

**2. Verify what you downloaded** — only if you downloaded it. Skip this if you built from
source, or if you are already inside an unpacked archive that you verified on the way in:

```sh
sha256sum -c tn-gov-data-mcp-<version>-<target>.tar.gz.sha256
gh attestation verify tn-gov-data-mcp-<version>-<target>.tar.gz \
  --repo aymenbelarbi/tn-gov-data-mcp
```

**3. Put it somewhere and point a client at it:**

```sh
# Built from a clone, from the repository root:
sudo install -m 755 target/release/tn-opendata-mcp /usr/local/bin/
# From inside an unpacked release archive instead:
# sudo install -m 755 tn-opendata-mcp /usr/local/bin/
```

- Claude Desktop → [`claude-desktop/config.json`](claude-desktop/config.json)
- Cursor → [`cursor/mcp.json`](cursor/mcp.json)
- Claude Code → no file to edit; run this once, then check it with `claude mcp list`
  or `/mcp` inside a session:

  ```sh
  claude mcp add --transport stdio --scope user tn-opendata -- /usr/local/bin/tn-opendata-mcp
  ```

**4. Restart the client and ask it something** from
[`prompts/flagship-path.md`](prompts/flagship-path.md).

No environment variables, no API keys, no accounts. Every portal is public and
keyless — which is the whole reason this can be installed in five minutes.

## Which binary

`tn-opendata-mcp` is the one to start with. It serves all four CKAN portals
from one process, which matters beyond convenience: the national catalog
harvests the sector portals, so it can answer from a sibling when one portal is
down. Given that three of the four are measurably flaky, that happens.

| Binary | Serves |
|---|---|
| **`tn-opendata-mcp`** | **All four CKAN portals — start here** |
| `tn-datagovtn-mcp` | The national catalog alone |
| `tn-agridata-mcp` | Agriculture |
| `tn-openculture-mcp` | Culture |
| `tn-transport-mcp` | Transport |
| `tn-ins-mcp` | National Institute of Statistics — a Prognoz BI platform, not CKAN |
| `tn-environnement-mcp` | Ministry of Environment inventories — a scraped website, not CKAN |
| `tn-interieur-mcp` | Ministry of the Interior — 210 datasets, a CakePHP site, not CKAN |

The per-portal binaries exist for debugging and specialist installs. Install
several at once if you like; they are separate MCP servers and do not conflict.

## The one thing worth knowing first

**Most of this catalog is files, not queryable tables.** Only 3.7% of the
national catalog is loaded into CKAN's DataStore; agridata is the exception at
roughly 62%.

A server exposing only DataStore queries could answer a small fraction of
questions about Tunisian open data and would return "no data" for the rest —
which is wrong, because the data is there, in a spreadsheet. So
`read_tabular_resource` downloads and parses the file, and
`query_tabular_dataset` returns a *successful* result naming that tool when a
resource has no DataStore entry, rather than an error.

That is the flagship path, and it is what
[`prompts/flagship-path.md`](prompts/flagship-path.md) walks through.

## Remote mode

Everything above is local stdio, the default, which needs no configuration and
opens no port. For a shared team server, or a client that runs somewhere else
and connects over HTTPS, start with [`hosted/`](hosted/) — it has the
environment to copy and the one setting that silently refuses every request when
you forget it. The full reference is the remote-mode section of
[`DEPLOYMENT.md`](../docs/04-ops-reference/DEPLOYMENT.md).

## Directory

| Path | What |
|---|---|
| `claude-desktop/` | Claude Desktop configuration |
| `cursor/` | Cursor configuration |
| `hosted/` | A server behind a proxy, for clients that connect over HTTPS |
| `prompts/` | Prompts demonstrating the flagship path |
| `cli/` | Talking to a server by hand, for debugging |

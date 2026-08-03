# tn-gov-data-mcp

Model Context Protocol servers for the Tunisian government open-data portals — written in
Rust, distributed as static binaries, read-only by design.

> **Status: alpha.** Three servers are built and serving twelve tools — the four CKAN
> portals, the statistics portal and the environment ministry. Two portals are unreachable
> from CI and their servers are not built yet; see the
> [open issues](../../issues) for what remains and
> [`docs/07-reference/RECON-2026-08.md`](docs/07-reference/RECON-2026-08.md) for measured
> ground truth on every portal.

## Quickstart

```sh
cargo build --release --bin tn-opendata-mcp
sudo install -m 755 target/release/tn-opendata-mcp /usr/local/bin/
```

Then point a client at it — [`examples/`](examples/) has working configuration for Claude
Desktop and Cursor, and a [prompt set](examples/prompts/flagship-path.md) for the path this
project exists to make possible: find a dataset, discover it is not DataStore-queryable,
read the spreadsheet anyway.

No API keys, no accounts, no environment variables. Every portal is public and keyless.

## What this gives a model

Roughly **4,500 datasets** across four live CKAN catalogs, plus **78 statistical cubes**
from the National Institute of Statistics — searchable, with metadata, and with row-level
access to the tables and spreadsheets underneath.

| Portal | What is there | Datasets |
|---|---|---|
| catalog.data.gov.tn | National catalog; harvests the sector portals | 2,897 |
| catalog.agridata.tn | Agriculture, water, fisheries, live climate stations | 1,132 |
| www.openculture.gov.tn | Museums, festivals, heritage, libraries | 328 |
| catalogue-data.transport.tn | Stops, collective taxi lines, GTFS | 136 |
| dataportal.ins.tn | National accounts, census, CPI, employment | 78 cubes |
| opendata.interieur.gov.tn | Road safety, administrative divisions | 210 |
| www.environnement.gov.tn | Agency data inventories | 7 workbooks |

## Design decisions worth knowing up front

**Reading files is a first-class feature, not a fallback.** Only **7.5%** of the national
catalog's resources are queryable through CKAN's DataStore; the rest are XLSX (1,212), CSV
(1,203) and XLS (492) files. A DataStore-only server would reach under a tenth of the
catalog, so `read_tabular_resource` downloads and parses those files directly.

**Everything is read-only.** No write operations are implemented anywhere. Not disabled by
configuration — absent from the code.

**Upstream reality is documented, not hidden.** Five of the nine originally documented
endpoints turned out to be wrong or dead. Rather than paper over that, every endpoint claim
is backed by a live probe recorded in the reconnaissance document, and a portal that cannot
answer is marked unavailable with a reason rather than faked.

## Transports

| Mode | Transport | Use |
|---|---|---|
| Local desktop | stdio | Claude Desktop, Cursor, local CLI — the default |
| Team / remote | Streamable HTTP | Shared deployments, authenticated at the MCP edge |

HTTP+SSE is deprecated upstream and is not implemented.

## Trust assumptions

Read these before deploying anywhere shared:

- **All portal responses are untrusted input.** Metadata, table rows and downloaded files
  are validated at the boundary and never treated as safe because a government published
  them.
- **Two portals serve no HTTPS at all** — `www.openculture.gov.tn` and
  `dataportal.ins.tn` reset connections on port 443. Traffic to them is plaintext. The
  configuration must declare this deliberately; it is never a silent downgrade.
- **One portal ships a broken TLS chain.** `*.data.gov.tn` presents the wrong Sectigo
  intermediate, so the chain cannot be built by rustls (which, unlike browsers, does not
  chase AIA). We pin the correct intermediate. **Certificate verification is never
  disabled** — CI fails the build if a bypass appears anywhere in the tree.
- **Outbound access is allowlisted.** A portal client cannot fetch an arbitrary URL, even
  though resource URLs come from portal metadata and legitimately point at sibling portals.
- **No credentials are required or accepted** for the upstream portals; they are public.
  Remote deployments still authenticate at the MCP edge.

## Build

```sh
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
```

Toolchain is pinned in `rust-toolchain.toml` (1.94). Workspace MSRV is 1.88, set by
`rmcp` 3.1.

Live portal tests are feature-gated and excluded from default CI — several portals are
measurably flaky and would produce false failures.

## Documentation

| Start here | For |
|---|---|
| [`docs/00-index/DOCS-INDEX.md`](docs/00-index/DOCS-INDEX.md) | Map of everything |
| [`docs/07-reference/RECON-2026-08.md`](docs/07-reference/RECON-2026-08.md) | Measured portal facts — read before trusting any endpoint claim |
| [`docs/02-server-specs/`](docs/02-server-specs/) | Per-portal specifications |
| [`docs/01-program/ARCHITECTURE.md`](docs/01-program/ARCHITECTURE.md) | Shared architecture |
| [`docs/01-program/SECURITY-MODEL.md`](docs/01-program/SECURITY-MODEL.md) | Threat model and controls |
| [`docs/06-runbooks/`](docs/06-runbooks/) | Startup, smoke tests, troubleshooting, incidents |
| [`docs/04-ops-reference/DEPLOYMENT.md`](docs/04-ops-reference/DEPLOYMENT.md) | Installing, and the remote-mode section |
| [`docs/04-ops-reference/COMPATIBILITY.md`](docs/04-ops-reference/COMPATIBILITY.md) | Protocol version, and what counts as a breaking change |
| [`docs/04-ops-reference/OBSERVABILITY.md`](docs/04-ops-reference/OBSERVABILITY.md) | Logs, metrics, and the portal-drift alert |
| [`docs/04-ops-reference/RELEASE.md`](docs/04-ops-reference/RELEASE.md) | Cutting a release, and verifying one |

## Known limitations

The full list is in
[`docs/04-ops-reference/KNOWN-LIMITATIONS.md`](docs/04-ops-reference/KNOWN-LIMITATIONS.md).
The ones most likely to affect you:

- PDF resources (419 on the national catalog) are not readable in v1.
- `data.industrie.gov.tn` is down — Drupal 7 with a failed database. Its 280 datasets are
  reachable through the national catalog instead.
- `registre.data.gov.tn` holds 6 records, 3 of them test data.
- CKAN `datastore_search_sql` is unavailable on data.gov.tn (HTTP 500), so there is no
  arbitrary-SQL tool. This is also the safer design.

## Licence

Apache-2.0. See [`LICENSE`](LICENSE).

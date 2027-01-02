# MCP Bundles

A bundle is one file, ending in `.mcpb`, that holds a server and a manifest telling an
assistant how to start it. An assistant that installs bundles opens the file directly, so
there is nothing to unpack and no configuration file to edit. This page says which bundles
exist, how to install and check one, what it can do on your computer and how to build one
for your own machine.

A bundle is a second way to install the same program. The archive and the build from source
in the [README](../../README.md#1-install) stay the main ones.

![Installing a server from a bundle: if the release page has a bundle for your system, download it with SHA256SUMS and check the checksum. If it has none, build a bundle for your own machine, or install the program as the README describes. Open the bundle with the assistant, which shows the bundle's name, description and tools and may warn that it is not signed. Then check that it works, as for any other install.](../assets/diagrams/bundle-install.svg)

## Which bundles exist

From version 0.13.0, the local release route packs one bundle for each server. The fifth,
`tn-publications-mcp`, joined with version 1.5.0. The sixth, `tn-geo-mcp`, joins with the first
release after 1.9.0.
The four single-portal programs are for debugging a portal and have none.

| Bundle | What the server reads |
|---|---|
| `tn-opendata-mcp-<version>-<platform>-<processor>.mcpb` | The national catalog, the agriculture, transport and culture portals, and the datasets on Tunisia of the Humanitarian Data Exchange |
| `tn-ins-mcp-<version>-<platform>-<processor>.mcpb` | The National Institute of Statistics |
| `tn-environnement-mcp-<version>-<platform>-<processor>.mcpb` | The Ministry of Environment's data inventories |
| `tn-interieur-mcp-<version>-<platform>-<processor>.mcpb` | The Ministry of the Interior's catalogue |
| `tn-publications-mcp-<version>-<platform>-<processor>.mcpb` | What public bodies put on their own sites: the finance ministry's budget and debt series, bulletins and laws, the energy reports, wholesale food prices and daily rain, the Central Bank's rates and external debt, public tenders, foreign trade and the census files; what Eurostat and UN Comtrade recorded of Tunisia's trade; and the water cuts that citizens reported |
| `tn-geo-mcp-<version>-<platform>-<processor>.mcpb` | For units and points, nothing over the network: the codes, names and outlines are inside it. For places, files of the national, agriculture and culture portals and the map services of seven bodies |

A bundle holds one program for one operating system and one processor.

| Your computer | Bundle |
|---|---|
| Linux, Intel or AMD | `linux-x86_64`, packed and started on the release machine |
| Linux, ARM | None. From 0.15.0 a release has an ARM archive, and no bundle is packed from it: install the programs from the archive |
| macOS | None yet. It needs the program built on macOS |
| Windows | None yet. It needs the program built on Windows |

A bundle only helps on the system it was built for. If your assistant runs on macOS or
Windows, the Linux bundles do not serve it: either
[build a bundle yourself](#build-a-bundle-for-your-own-machine) or install the program as
the README describes.

Each bundle also carries `LICENSE`, `DATA-NOTICES.txt` and `THIRD-PARTY-NOTICES.txt`. The data
notices name the publisher and the terms of each data set a program holds. From version 0.14.0 the
`tn-opendata-mcp` program serves a [table preview](TABLE-PREVIEW.md) page, and the notices
are for the script inside that page.

## Install a bundle

1. Download the bundle and `SHA256SUMS` from the release page into one folder.
2. Check the file: `sha256sum -c --ignore-missing SHA256SUMS` (`shasum -a 256 -c --ignore-missing SHA256SUMS` on macOS) prints the bundle's name and
   `OK`. No bundle is signed, so the checksum is the only proof the file arrived intact.
3. Open the bundle with the assistant. The packaging tool's documentation says to drag the
   file onto Claude Desktop. As of 2026-12-19 this was not run in a real assistant here; see
   [`CLIENT-VERIFICATION.md`](../07-reference/CLIENT-VERIFICATION.md).

The assistant shows the bundle's name, description and tool list, and may warn that it is
not signed. A bundle asks for no setting, because the servers need no account and no key.

Then [check that it works](../../README.md#3-check-that-it-works), as for any other install.

## What a bundle can do on your computer

The bundle format has no sandbox. An installed bundle runs with your own rights, like any
program you install. What limits these servers is their own code.

No tool writes to a portal, and no tool takes a path to a file on your computer.
[`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md) says how that is held.

The servers contact only the portals' own hosts. Every request, and every redirect, is
checked against a host allowlist compiled into the program.

The only other process a server starts is itself. A legacy XLS workbook or a PDF is parsed
by the same program started again as a worker, which is stopped when it passes a time limit
or a memory limit ([`parser-worker.md`](../05-architecture/parser-worker.md)).

A bundle passes no setting to the program. The proxy variables and the other settings in
[`DEPLOYMENT.md`](DEPLOYMENT.md#environment) apply only if the assistant itself was started
with them.

## Build a bundle for your own machine

You need Rust (see the README), `python3`, and Node.js for its `npx` command. Node.js 22
was used here; no older version was tried.

```sh
cargo build --release --bin tn-opendata-mcp
./scripts/package-mcpb.sh tn-opendata-mcp 1.0.0 target/release/tn-opendata-mcp dist
```

The second command writes `dist/tn-opendata-mcp-1.0.0-<platform>-<processor>.mcpb` and a
`.sha256` beside it. Give it the version in `Cargo.toml`.

On first use `npx` downloads the packaging tool, `@anthropic-ai/mcpb`, at the version the
script pins. Set `MCPB_CLI` to an installed copy to run without the npm registry. The script
has been run on Linux only.

## How a bundle is made and checked

`scripts/package-mcpb.sh` packs one server. `scripts/release-local.sh` runs it for the four
servers, from the programs it has just smoke-tested, and lists each bundle in
`release-manifest.txt` and in `SHA256SUMS`.

| Step | What it proves |
|---|---|
| The program is started with no network and asked for its tools | The manifest's tool list is the program's own, not a typed copy |
| `mcpb validate`, the official tool | The manifest is one an assistant accepts |
| `mcpb pack`, then `mcpb unpack` into a new folder | The file is a bundle the official tool can open |
| The program is started from the unpacked copy | It is still executable, answers `initialize` and `tools/list`, lists the manifest's tools and exits when its input closes |
| `tests/conformance/tests/mcpb_bundles.rs` | Each manifest in `scripts/mcpb/` names a server that exists, asks for no setting, and the packaging tool is pinned |

A release run packs bundles only where `npx` is installed. Without it the run stays
releasable, and the manifest says that no bundle was packed and why.

A bundle that fails one of the steps above is deleted and listed in the manifest with the
reason.

## The MCP Registry entry

From 0.15.0, `release-local.sh` also writes one `server.json` per bundled
program, in `server-json/<program>/server.json` of the release folder. A `server.json` is the
file the [MCP Registry](https://modelcontextprotocol.io/registry/package-types) reads to list a
server. It is made by `scripts/make-server-json.py` from the same manifest as the bundle
(`scripts/mcpb/<program>.json`: title, description, repository) and from the bundle's own
`.sha256`, so the two cannot disagree. Each bundle is one `mcpb` package whose address is the
bundle's file on the release page of the tag, with its SHA-256, as the registry requires.

The file is checked against the registry's JSON schema without a network. The repository keeps
a copy, `scripts/registry/server.schema.json`; `scripts/registry/server.schema.SOURCE.txt`
gives its address, `https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json`,
and the day it was fetched, 2026-12-20. The check needs the Python module `jsonschema`; where
it is not installed the script runs a smaller check of the required fields, patterns and
lengths and prints which of the two ran. The test `tests/conformance/tests/server_json.rs`
shows that a file without `name`, `description` or `version`, or with a bad checksum, is refused.

The registry's name for each program is `io.github.aymenbelarbi/<program>`. The registry
verifies that namespace by the owner's GitHub sign-in, so the owner confirms it before anything
is published.

Listing the servers in the registry is the owner's step and is not done by the release route:
the registry takes an entry only for a public repository and a published release, and the
owner signs in to it. The steps are in [RELEASE.md](RELEASE.md#the-mcp-registry). Whether the
registry accepts these files has not been tried.

## What is not done

| Not done | Why |
|---|---|
| No bundle for macOS or Windows | Each needs the program built on that system |
| No bundle for Linux ARM | The release route builds the ARM programs and packs no bundle from them. Whether any assistant installs bundles on Linux ARM is not known. Install from the archive |
| No bundle is signed | Signing needs a certificate, which is the maintainer's to obtain |
| No install in a real assistant has been recorded | The checks above stop at the official packaging tool and at starting the program from the unpacked bundle |
| No entry in the MCP Registry | It needs a published release and the owner's sign-in; the repository is public since 2026-12-21 ([RELEASE.md](RELEASE.md#the-mcp-registry)) |

## Related documents

- [README, Install](../../README.md#1-install): the archive and the build from source.
- [`TABLE-PREVIEW.md`](TABLE-PREVIEW.md): the page `tn-opendata-mcp` serves, whose script the notices cover.
- [`CLIENT-VERIFICATION.md`](../07-reference/CLIENT-VERIFICATION.md): which installs were seen in a real assistant, and on which day.
- [`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md): how "only reads" and the host allowlist are held.

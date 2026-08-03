# tn-gov-data-mcp

**Let your AI assistant look things up in Tunisian government open data.**

Ask Claude *"which museums are within 20 km of Sousse?"* or *"what did Tunisia's
population do between 2000 and 2014?"* and get an answer taken from the government's
own published data — with the source URL attached, so you can check it.

This repository is a family of small programs (**MCP servers**) that connect an AI
assistant to **six Tunisian government data portals**: roughly **4,500 datasets** and
**78 statistical cubes**. Written in Rust, distributed as self-contained binaries,
**read-only by design** — they can look, they cannot touch.

```
> Which museums are near Sousse?

  Claude called find_cultural_sites(query: "musée", near_latitude: 35.83,
                                    near_longitude: 10.64, within_km: 20)

  4 results, nearest first:
    2.1 km   Musée archéologique de Sousse
    3.4 km   Musée de Sousse — Dar Essid
   14.8 km   Musée d'El Jem
   18.2 km   Musée de Monastir
  Source: http://www.openculture.gov.tn — retrieved 2026-08-03
```

> **Status: alpha, v0.1.0, not yet released as a download.**
> Three server programs are built and serve **fifteen tools** across six portals. Two
> further portals are unreachable from CI and have no server yet. See
> [open issues](../../issues) for what remains and
> [`RECON-2026-08.md`](docs/07-reference/RECON-2026-08.md) for measured, dated evidence
> about every portal. Today you build from source; see [Install](#4-install).

---

## Contents

| # | Section | Read this if… |
|---|---|---|
| 1 | [What is MCP, in plain words](#1-what-is-mcp-in-plain-words) | you have never used an MCP server |
| 2 | [What you can actually ask](#2-what-you-can-actually-ask) | you want to know if this is useful to you |
| 3 | [Which program do I install?](#3-which-program-do-i-install) | you are ready to pick one |
| 4 | [Install](#4-install) | you want it on your machine |
| 5 | [Connect it to your AI assistant](#5-connect-it-to-your-ai-assistant) | you have the program and need to wire it up |
| 6 | [A complete worked example](#6-a-complete-worked-example) | you want to see the whole thing in motion |
| 7 | [All fifteen tools](#7-all-fifteen-tools) | you want the full reference |
| 8 | [The portals, and what is in them](#8-the-portals-and-what-is-in-them) | you want to know what data exists |
| 9 | [Why "reading files" is the whole point](#9-why-reading-files-is-the-whole-point) | you wonder why this isn't just a database query |
| 10 | [Configuration](#10-configuration) | you are deploying it somewhere shared |
| 11 | [Troubleshooting](#11-troubleshooting) | something is not working |
| 12 | [Is it safe?](#12-is-it-safe) | you are about to run it on a work machine |
| 13 | [Known limitations](#13-known-limitations) | you hit something odd and want to know if it's expected |
| 14 | [For developers](#14-for-developers) | you want to build, test or contribute |
| 15 | [Documentation map](#15-documentation-map) | you want to go deeper |
| 16 | [All the links](#16-all-the-links) | you want the portals and specs in one place |

---

## 1. What is MCP, in plain words

An AI assistant on its own can only use what it was trained on. It cannot look anything
up. **MCP** — the *Model Context Protocol* — is an open standard that lets you plug
tools into an assistant so it *can*. Anthropic describes it as
["a USB-C port for AI applications"](https://modelcontextprotocol.io/): one standard
socket, many things you can plug into it.

An **MCP server** is one of those things you plug in. This repository is a set of MCP
servers for Tunisian government data.

Three things worth knowing before you start:

| Question | Answer |
|---|---|
| Does it run in the cloud? | No. By default it runs **on your own computer**, started automatically by your AI app. Nothing is sent to us — we have no server. |
| Do I need an account or API key? | **No.** Every Tunisian portal here is public and keyless. |
| Can it change or delete government data? | **No.** There are no write operations anywhere in the code — not disabled by a setting, simply absent. |

### How a question becomes an answer

```mermaid
flowchart LR
    U["You<br/><i>“Which museums<br/>are near Sousse?”</i>"] --> C["Your AI app<br/>Claude Desktop / Cursor"]
    C -->|"MCP over stdio<br/>(a pipe on your own machine)"| S["tn-opendata-mcp<br/><i>the program you install</i>"]
    S -->|"HTTPS request"| P[("Tunisian<br/>government<br/>portal")]
    P -->|"raw data"| S
    S -->|"tidy rows + source URL<br/>+ any caveats"| C
    C --> A["An answer you can check"]

    style U fill:#e8f0fe,stroke:#4285f4
    style A fill:#e6f4ea,stroke:#34a853
    style P fill:#fef7e0,stroke:#f9ab00
```

You type a question. Your AI app decides which tool can answer it, and calls this
program. The program talks to the government portal, tidies up what comes back, and
hands it over **with the source URL and any warnings attached**. Your assistant writes
the answer.

**Key idea:** the assistant does not invent the numbers. It asks this program, and this
program asks the government portal. If the portal is down, you are told the portal is
down — you are not given a plausible-looking guess.

---

## 2. What you can actually ask

Real questions, and the tool that answers each one. You do not type tool names — your
assistant picks them. This table is here so you can judge whether this is useful to you.

| You ask… | Tool used | Portal |
|---|---|---|
| "Which museums and archaeological sites are within 20 km of Sousse?" | `find_cultural_sites` | Culture |
| "What festivals happen in Nabeul?" | `find_cultural_events` | Culture |
| "Find datasets about water resources" | `search_tunisian_open_data` | National / Agriculture |
| "What's in the dataset `liste-des-sites-archeologiques`?" | `get_dataset_metadata` | Any CKAN portal |
| "What columns does that spreadsheet have?" | `get_resource_schema` | Any CKAN portal |
| "Show me the rows where governorate = Sfax" | `query_tabular_dataset` | Any CKAN portal |
| "Open that XLSX file and show me the first 50 rows" | `read_tabular_resource` | Any CKAN portal |
| "What themes/categories exist on the national catalog?" | `list_themes` | Any CKAN portal |
| "Which portals can you reach right now?" | `list_portals` | — (status of all four) |
| "What statistics does the INS publish?" | `list_ins_cubes` | Statistics (INS) |
| "Find the indicator for total population" | `search_ins_indicators` | Statistics (INS) |
| "Give me Tunisia's population from 2000 to 2014" | `get_ins_observations` | Statistics (INS) |
| "What data does the environment ministry hold?" | `list_environment_inventories` | Environment |
| "Read ANPE's inventory spreadsheet" | `read_environment_inventory` | Environment |

Things it **cannot** do, so you don't waste time trying:

| Not supported | Why |
|---|---|
| Reading PDF files | Not implemented in v1 — 419 resources on the national catalog are PDFs |
| Arbitrary SQL against a dataset | The portal's SQL endpoint returns HTTP 500; it is also safer without it |
| Writing, editing or uploading anything | Read-only by design |
| Interior-ministry or business-register data | Those portals do not answer from CI; see [issues #33/#34](../../issues) |

---

## 3. Which program do I install?

There are seven programs in this repository. **Most people want `tn-opendata-mcp`.**

| Program | Covers | Tools | Install it if… |
|---|---|---|---|
| **`tn-opendata-mcp`** ⭐ | All four CKAN portals: national, agriculture, transport, culture | **9** | …you are not sure. **Start here.** |
| `tn-ins-mcp` | Statistics (INS): population, GDP, employment, prices | **4** | …you want official statistics over time |
| `tn-environnement-mcp` | Ministry of Environment agency inventories | **2** | …you want to know what environmental data exists |
| `tn-datagovtn-mcp` | National catalog only | 9 | …you are debugging one portal |
| `tn-agridata-mcp` | Agriculture portal only | 9 | …you are debugging one portal |
| `tn-transport-mcp` | Transport portal only | 9 | …you are debugging one portal |
| `tn-openculture-mcp` | Culture portal only | 9 | …you are debugging one portal |

**Why the bundled one is better than the four single-portal ones:** the national catalog
*harvests* the sector portals, so it usually holds a copy of what they publish. When one
portal is down, `tn-opendata-mcp` can often answer from a sibling. A single-portal binary
cannot.

**You can install more than one.** Running `tn-opendata-mcp` *and* `tn-ins-mcp` together
gives your assistant 13 tools. They are separate processes and do not interfere.

### Which program reads which portal

```mermaid
flowchart LR
    subgraph BUNDLE ["tn-opendata-mcp — the default, 9 tools"]
        direction TB
        B1["search / metadata / schema<br/>rows / files / themes / portals"]
        B2["find_cultural_sites<br/>find_cultural_events"]
    end
    subgraph INS ["tn-ins-mcp — 4 tools"]
        I1["cubes / indicators<br/>observations"]
    end
    subgraph ENV ["tn-environnement-mcp — 2 tools"]
        E1["inventories"]
    end

    B1 --> P1["catalog.data.gov.tn<br/>2,897 datasets"]
    B1 --> P2["catalog.agridata.tn<br/>1,132 datasets"]
    B1 --> P3["catalogue-data.transport.tn<br/>136 datasets"]
    B1 --> P4["www.openculture.gov.tn<br/>328 datasets"]
    B2 --> P4
    I1 --> P5["dataportal.ins.tn<br/>78 cubes"]
    E1 --> P6["environnement.gov.tn<br/>7 workbooks"]

    style BUNDLE fill:#e8f0fe,stroke:#4285f4
    style INS fill:#f3e8fd,stroke:#a142f4
    style ENV fill:#e6f4ea,stroke:#34a853
```

---

## 4. Install

> **v0.1.0 has not been tagged yet, so there is nothing on the Releases page to
> download.** Building from source is currently the only path. Option A below describes
> what the download will look like once a release is cut, so the instructions are ready
> when it is.

### Option A — download a pre-built binary *(once a release exists)*

Go to the [**Releases page**](../../releases) and download the archive for your machine.
Each archive contains **all seven programs**.

| Your computer | Archive to download |
|---|---|
| Mac, Apple Silicon (M1/M2/M3/M4) | `tn-gov-data-mcp-<version>-aarch64-apple-darwin.tar.gz` |
| Mac, Intel | `tn-gov-data-mcp-<version>-x86_64-apple-darwin.tar.gz` |
| Windows | `tn-gov-data-mcp-<version>-x86_64-pc-windows-msvc.zip` |
| Linux, Intel/AMD | `tn-gov-data-mcp-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux, ARM (Raspberry Pi 4+, ARM servers) | `tn-gov-data-mcp-<version>-aarch64-unknown-linux-musl.tar.gz` |

Not sure which Mac you have? Apple menu → *About This Mac*. If it says "Apple M…", take
the Apple Silicon one.

**macOS / Linux:**

```sh
# 1. Unpack (adjust the filename to what you downloaded)
tar -xzf tn-gov-data-mcp-0.1.0-aarch64-apple-darwin.tar.gz

# 2. Move the bundled server somewhere your system can find it
sudo install -m 755 tn-gov-data-mcp-0.1.0-aarch64-apple-darwin/tn-opendata-mcp /usr/local/bin/

# 3. Check it runs — this asks it for its tool list and prints the count
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"cli","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | tn-opendata-mcp 2>/dev/null | tail -1 | grep -o '"name"' | wc -l
# expect: 9
```

There is no `--help`: an MCP server has no command line. Started with no input it
simply waits on stdin, which is exactly what your AI app will do to it.

**Windows (PowerShell):** unzip the archive, then note the full path to
`tn-opendata-mcp.exe` — you will paste that path into your AI app's config in
[section 5](#5-connect-it-to-your-ai-assistant). There is no installer.

**Verify what you downloaded** (recommended, and easy):

```sh
# The release publishes SHA256SUMS alongside the archives
sha256sum -c tn-gov-data-mcp-0.1.0-aarch64-apple-darwin.tar.gz.sha256
```

Releases also carry [SLSA build provenance](https://slsa.dev/) and a CycloneDX SBOM, so
you can prove an archive came from this repository's CI and see every dependency in it.

### Option B — build from source

You need [Rust](https://rustup.rs/) (one command installs it; it is a normal user-space
install and needs no admin rights).

```sh
# 1. Install Rust if you don't have it
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 2. Get the code
git clone https://github.com/aymenbelarbi/tn-gov-data-mcp.git
cd tn-gov-data-mcp

# 3. Build the bundled server (takes a few minutes the first time)
cargo build --release --bin tn-opendata-mcp

# 4. Install it
sudo install -m 755 target/release/tn-opendata-mcp /usr/local/bin/
```

Want the statistics server too? `cargo build --release --bin tn-ins-mcp`, same install
step. To build all seven at once: `cargo build --release`.

| | |
|---|---|
| Build time, first run | ~3–6 minutes |
| Disk used by `target/` | ~3 GB (safe to delete afterwards with `cargo clean`) |
| Rust version needed | 1.88 or newer (the repo pins 1.94 via `rust-toolchain.toml`) |

---

## 5. Connect it to your AI assistant

Your AI app reads a small JSON config file that says "here is a program, run it".

### Where the config file lives

| App | Operating system | File path |
|---|---|---|
| **Claude Desktop** | macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop** | Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop** | Linux | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | all | `~/.cursor/mcp.json` (global) or `.cursor/mcp.json` in a project |
| **Claude Code** | all | run `claude mcp add` — no file editing needed |

In Claude Desktop you can also reach the file from **Settings → Developer → Edit
Config**. If the file does not exist, create it.

### What to put in it

Paste this, replacing nothing if you installed to `/usr/local/bin`:

```json
{
  "mcpServers": {
    "tn-opendata": {
      "command": "/usr/local/bin/tn-opendata-mcp"
    }
  }
}
```

**Windows** — note the doubled backslashes, which JSON requires:

```json
{
  "mcpServers": {
    "tn-opendata": {
      "command": "C:\\Users\\you\\Downloads\\tn-gov-data-mcp-0.1.0-x86_64-pc-windows-msvc\\tn-opendata-mcp.exe"
    }
  }
}
```

**Running more than one server** — add more entries. This gives your assistant all 15
tools:

```json
{
  "mcpServers": {
    "tn-opendata": {
      "command": "/usr/local/bin/tn-opendata-mcp"
    },
    "tn-ins": {
      "command": "/usr/local/bin/tn-ins-mcp",
      "env": {
        "TN_INS_CACHE_DIR": "/tmp/tn-ins-cache"
      }
    },
    "tn-environnement": {
      "command": "/usr/local/bin/tn-environnement-mcp"
    }
  }
}
```

> `TN_INS_CACHE_DIR` is optional but worth setting for the statistics server: it saves
> the 2.3 MB indicator dictionary to disk so it is not re-downloaded on every start from
> a portal that is slow. See [Configuration](#10-configuration).

### Restart, then check it worked

**Fully quit and reopen the app** — closing the window is not enough on macOS.

| App | Where to look |
|---|---|
| Claude Desktop | A tools/plug icon appears in the message box. Click it — you should see the tool names listed. |
| Cursor | Settings → MCP. The server shows a green dot and a tool count. |
| Claude Code | Run `/mcp` |

Then just ask a question — *"which portals can you reach?"* is a good first one, because
it exercises the network without needing you to know any dataset names.

Ready-made configuration files live in [`examples/`](examples/):
[Claude Desktop](examples/claude-desktop/), [Cursor](examples/cursor/),
[command line](examples/cli/), and a [prompt set](examples/prompts/flagship-path.md).

---

## 6. A complete worked example

This is the path this project exists to make possible: **find a dataset, discover its
rows are not queryable, and read the spreadsheet anyway.** Most of the Tunisian catalog
works like this, and a naive MCP server would give up at step 3.

### Step 1 — you ask

> "Find Tunisian datasets about archaeological sites, and show me what's in one."

### Step 2 — the assistant searches

```jsonc
// Tool call
search_tunisian_open_data({ "query": "sites archéologiques", "limit": 5 })
```

```jsonc
// Response (abbreviated)
{
  "data": {
    "portal": "data-gov-tn",
    "total": 12,
    "datasets": [
      {
        "name": "liste-des-sites-archeologiques",
        "title": "Liste des sites archéologiques",
        "resource_count": 2,
        "queryable_resource_count": 1     // ← only 1 of 2 can be queried directly
      }
      // …
    ]
  },
  "provenance": {
    "source": "data-gov-tn",
    "retrieved_at": 1785110400
  },
  "caveats": []
}
```

### Step 3 — the assistant looks inside the dataset

```jsonc
get_dataset_metadata({ "dataset": "liste-des-sites-archeologiques" })
```

```jsonc
{
  "data": {
    "title": "Liste des sites archéologiques",
    "organization": "ministere-des-affaires-culturelles",
    "license": "Licence Ouverte / Open Licence",
    "queryable_resource_count": 1,
    "resources": [
      {
        "id": "309c3fd4-fbb3-4ee5-8aa6-14aff45f6de3",
        "format": "CSV",
        "datastore_active": true,
        "access": "Rows are queryable — use query_tabular_dataset."
      },
      {
        "id": "8b1f…",
        "format": "XLSX",
        "datastore_active": false,
        "access": "Not in the DataStore — use read_tabular_resource to parse the file."
      }
    ]
  }
}
```

**This is the important moment.** Each resource carries an `access` sentence naming the
tool to use next. The assistant does not have to guess, and it does not hit a dead end
on the XLSX.

### Step 4a — the queryable resource

```jsonc
query_tabular_dataset({
  "resource_id": "309c3fd4-fbb3-4ee5-8aa6-14aff45f6de3",
  "filters": { "Gouvernorat": "Sousse" },
  "limit": 3
})
```

```jsonc
{
  "data": {
    "matched": 11,
    "returned": 3,
    "rows": [
      { "Toponyme": "Sousse — Ribat", "Latitude": "35.8283", "Longitude": "10.6394" },
      { "Toponyme": "Sousse — Catacombes", "Latitude": "35.8226", "Longitude": "10.6305" },
      { "Toponyme": "Hergla — Site punique", "Latitude": "36.0300", "Longitude": "10.5100" }
    ]
  },
  "caveats": [
    { "kind": "Truncated", "returned": 3, "limit": 3 }
  ]
}
```

### Step 4b — the resource that is *not* queryable

```jsonc
read_tabular_resource({ "resource_id": "8b1f…", "limit": 50 })
```

The server downloads the XLSX, parses it, infers column types from the data, and returns
typed rows — plus a caveat if the header row was ambiguous:

```jsonc
{
  "data": {
    "format": "xlsx",
    "columns": [
      { "name": "Toponyme", "inferred_type": "text" },
      { "name": "Latitude", "inferred_type": "number" }
    ],
    "rows": [ /* … */ ]
  },
  "caveats": [
    { "kind": "UncertainHeader" },
    { "kind": "PortalSourcedText" }
  ]
}
```

### What every response carries

Every tool in this family returns the same envelope, so caveats can never be silently
dropped:

| Field | What it is |
|---|---|
| `data` | The actual result |
| `provenance.source` | Which portal it came from |
| `provenance.retrieved_at` | Unix timestamp of retrieval |
| `caveats` | Zero or more warnings — see below |

| Caveat | Means |
|---|---|
| `Stale` | Served from cache; the age in seconds is given |
| `Truncated` | More rows exist than were returned |
| `UncertainHeader` | The spreadsheet's header row could not be identified confidently |
| `PartialCoverage` | Something is missing — a portal is down, a filter excluded most of the catalog, or a resource has no schema. Always carries a sentence saying what. |
| `PlaintextTransport` | This portal has no HTTPS; the request crossed the network unencrypted |
| `PortalSourcedText` | Free text from the portal was truncated or had control characters stripped. It is untrusted input, labelled rather than silently filtered. |

---

## 7. All fifteen tools

Tool names are stable — they are pinned by a golden file
([`tests/conformance/golden/tool-surface.txt`](tests/conformance/golden/tool-surface.txt))
that fails CI if a name changes, because renaming a tool breaks anyone who wrote it into
a prompt.

### `tn-opendata-mcp` — open data catalogs (9 tools)

Every tool below takes an optional `portal` argument
(`data-gov-tn` · `agridata` · `transport` · `openculture`), defaulting to
`data-gov-tn`.

| Tool | What it does | Arguments |
|---|---|---|
| `list_portals` | Lists the four portals with live availability, detected CKAN capabilities, measured DataStore coverage and whether the portal is plain HTTP. **Call this first if unsure.** | *(none)* |
| `list_themes` | Theme slugs for the `theme` filter on search. Uses CKAN groups, not the portal's `national_theme` field — that one is polluted with test values and raw UUIDs. | `portal` |
| `search_tunisian_open_data` | Free-text search over French and Arabic titles, descriptions and tags. Says how many resources of each hit are DataStore-queryable. | `query`, `theme`, `format`, `spatial_name`, `spatial_level`, `temporal_frequency`, `datastore_only`, `limit` (1–50, default 10), `offset` |
| `get_dataset_metadata` | One dataset's full metadata: every resource with format, size, queryability, and an `access` sentence naming the tool to use next. Accepts slug or UUID. | **`dataset`** (required) |
| `get_resource_schema` | A resource's columns. Real field list for DataStore resources; for plain files it says so and names the tool that can read them. | **`resource_id`** (required) |
| `query_tabular_dataset` | Rows from a DataStore-backed resource: exact-match filters, full-text search, field selection, sorting, paging. If the resource is not in the DataStore it returns a **successful** result saying so with the download URL — not an error. | **`resource_id`**, `filters` (`{"col":"value"}`), `query`, `fields`, `sort`, `limit` (1–500, default 50), `offset` |
| `read_tabular_resource` | Downloads and parses the file: XLSX, XLS, CSV. Types inferred from data. PDF and unknown formats are refused rather than guessed at. | **`resource_id`**, `limit` (1–500, default 50), `offset` |
| `find_cultural_sites` | Museums, classified monuments, archaeological sites and regional libraries, by name or near a point. Reads **five pinned resources — 1,452 rows** — rather than making you search. | `query`, `near_latitude`, `near_longitude`, `within_km` (default 25), `limit` (1–200, default 50) |
| `find_cultural_events` | Festivals, with venue and category where recorded. Reads four pinned resources covering Nabeul, Sousse, Tozeur and a national list. Each row names its source dataset. | same as above |

> **Note on the two `find_cultural_*` tools.** The culture portal has 87 queryable
> resources with 87 *different* schemas — including real column names like
> `Non_ de _ festivals`, `musse_name_f` and `Categoris`, and one resource keyed entirely
> in Arabic. Nine of them are pinned in
> [`openculture.toml`](crates/tn-ckan-server/resources/openculture.toml) with the exact
> spellings the portal uses, verified against the live portal on 2026-08-03.

### `tn-ins-mcp` — national statistics (4 tools)

| Tool | What it does | Arguments |
|---|---|---|
| `list_ins_cubes` | The 78 statistical cubes and what each covers. **Start here.** | *(none)* |
| `describe_ins_cube` | One cube's dimensions and what can be retrieved from it. An unknown id returns suggestions, not an arbitrary near match. | **`cube`** (e.g. `C_NSO`) |
| `search_ins_indicators` | Searches a cube's indicator dictionary, ignoring accents (`irriguee` matches `irriguée`). Returns each hit's **numeric key**, its full path through the indicator tree, and the source attribution the portal states. | **`query`**, `cube` (default `C_NSO`), `dimension`, `limit` (1–50, default 10) |
| `get_ins_observations` | The actual numbers, for one or more indicators, optionally by region and year range. An empty result is never ambiguous: it says either "data exists but not in those years — here are the years that do exist" or "this selection has no data". | **`indicators`** (array of keys), `cube`, `region`, `from_year`, `to_year` |

**Why keys, not names:** the indicator tree is seven levels deep and names repeat across
branches. A name does not identify an indicator; the key does. Always
`search_ins_indicators` first.

### `tn-environnement-mcp` — environment ministry (2 tools)

| Tool | What it does | Arguments |
|---|---|---|
| `list_environment_inventories` | The seven agency inventories (ANGED, ANPE, APAL, BNG, CITET, ME, ONAS). Returns an **error** rather than an empty list if the ministry's page changes shape — zero workbooks means the HTML changed, not that agencies withdrew data. | *(none)* |
| `read_environment_inventory` | Parses one agency's spreadsheet into typed rows. | **`agency`** (e.g. `ANPE`), `limit` (1–500, default 50), `offset` |

---

## 8. The portals, and what is in them

| Portal | Covers | Size | DataStore coverage | Transport |
|---|---|---|---|---|
| [catalog.data.gov.tn](https://catalog.data.gov.tn) | National catalog; harvests the sector portals | 2,897 datasets | **73 of 971 sampled (7.5%)** | HTTPS (pinned intermediate) |
| [catalog.agridata.tn](https://catalog.agridata.tn) | Agriculture, water, fisheries; hourly climate stations | 1,132 datasets | **284 of 455 sampled (62%)** — best in the family | HTTPS |
| [catalogue-data.transport.tn](https://catalogue-data.transport.tn) | Stops, collective taxi lines, GTFS | 136 datasets | not sampled | HTTPS |
| [www.openculture.gov.tn](http://www.openculture.gov.tn) | Museums, festivals, heritage, libraries | 328 datasets | not sampled | ⚠️ **plain HTTP only** |
| [dataportal.ins.tn](http://dataportal.ins.tn) | National accounts, census, CPI, employment | 78 cubes, 7,361 indicators | n/a (not CKAN) | ⚠️ **plain HTTP only** |
| [environnement.gov.tn](https://www.environnement.gov.tn/open-data) | Agency data inventories | 7 workbooks | n/a (plain website) | HTTPS |

Every figure above is a measurement with a date, not an estimate — see
[`RECON-2026-08.md`](docs/07-reference/RECON-2026-08.md).

**Not covered yet:** `opendata.interieur.gov.tn` (road safety, administrative divisions)
and `registre.data.gov.tn` — neither answers from CI. `data.industrie.gov.tn` is down
entirely (Drupal 7 with a failed database), but its 280 datasets are reachable through
the national catalog.

---

## 9. Why "reading files" is the whole point

CKAN — the software behind four of these portals — has a "DataStore" that makes a
resource's rows queryable like a database table. **Most Tunisian resources are not in
it.**

| National catalog resources | Count | Queryable? |
|---|---|---|
| In the DataStore | 73 of 971 sampled | ✅ yes |
| XLSX files | 1,212 | ❌ file only |
| CSV files | 1,203 | ❌ file only |
| XLS files | 492 | ❌ file only |
| PDF files | 419 | ❌ not supported in v1 |

A DataStore-only MCP server would reach **under a tenth** of the catalog and would
answer "no data available" for the rest — which is false, and worse than useless because
it sounds authoritative.

So `read_tabular_resource` downloads the file and parses it. That is not a fallback; it
is the primary path. Consequences you will see:

- Column types are **inferred from the data**, because nothing declares them.
- When the header row is ambiguous, you get an `UncertainHeader` caveat rather than a
  tidy-looking table that quietly mislabels a column.
- Files are size-capped and row-capped, and truncation is always reported.

---

## 10. Configuration

**For normal desktop use you need none of this.** No environment variable is required in
stdio mode.

### Optional, any mode

| Variable | Default | Effect |
|---|---|---|
| `TN_MCP_TRANSPORT` | `stdio` | `http` switches to Streamable HTTP for shared deployments. Anything unrecognised falls back to `stdio` — the mode that cannot be exposed to a network by accident. |
| `TN_LOG_FORMAT` | human-readable | `json` for structured logs. Logs always go to **stderr**, never stdout — stdout carries the JSON-RPC stream. |
| `TN_DRIFT_BASELINE` | platform state directory | File recording portal-shape baselines, used to detect upstream drift. |
| `TN_INS_CACHE_DIR` | *(unset — in-memory)* | `tn-ins-mcp` only. Persists the 67 KB catalogue and 2.3 MB indicator dictionary to disk. Opt-in so a desktop-spawned server does not scatter state through your home directory. |

### Remote mode only (`TN_MCP_TRANSPORT=http`)

| Variable | Default | Effect |
|---|---|---|
| `TN_MCP_TOKEN` | **required** | Comma-separated bearer tokens, minimum length enforced. Generate with `openssl rand -hex 32`. **There is no way to disable authentication.** |
| `TN_MCP_BIND` | `127.0.0.1:8080` | Listen address |
| `TN_MCP_RPS` | `10` | Requests per second per client |
| `TN_MCP_BURST` | `20` | Burst allowance |
| `TN_MCP_MAX_BODY_BYTES` | `4194304` (4 MiB) | Maximum request body |
| `TN_MCP_ALLOWED_HOSTS` | loopback only | `Host` header allowlist (DNS-rebinding defence) |
| `TN_MCP_ALLOWED_ORIGINS` | *(none — check disabled)* | `Origin` header allowlist |
| `TN_MCP_DRAIN_SECONDS` | `20` | Graceful-shutdown drain window |

Full remote-deployment guidance:
[`docs/04-ops-reference/DEPLOYMENT.md`](docs/04-ops-reference/DEPLOYMENT.md).

| Mode | Transport | Use |
|---|---|---|
| Local desktop | stdio | Claude Desktop, Cursor, local CLI — **the default** |
| Team / remote | Streamable HTTP | Shared deployments, authenticated at the MCP edge |

HTTP+SSE is deprecated upstream and is deliberately not implemented.

---

## 11. Troubleshooting

| Symptom | Likely cause | Fix |
|---|---|---|
| No tools icon in Claude Desktop | The app was not fully restarted | Quit completely (⌘Q on macOS / right-click the tray icon on Windows), then reopen |
| "Server disconnected" immediately | Wrong path to the binary, or it isn't executable | Run the path from a terminal. On macOS/Linux: `chmod +x /path/to/tn-opendata-mcp` |
| Config edits seem ignored | The JSON is invalid | Paste it into a JSON validator. A trailing comma or a single backslash on Windows breaks it silently |
| macOS: "cannot be opened because the developer cannot be verified" | Gatekeeper quarantine on a downloaded binary | `xattr -d com.apple.quarantine /usr/local/bin/tn-opendata-mcp` |
| Tools appear but every call fails | No network, or a proxy is in the way | Ask "which portals can you reach?" — `list_portals` reports each portal's live status and the reason it failed |
| One portal is always unavailable | That portal is genuinely down; several are flaky | Use `tn-opendata-mcp`, which can often answer from the national catalog instead |
| A search returns nothing for an obvious term | Titles are in French and Arabic | Try the French term (`sites archéologiques`, not `archaeological sites`) |
| `query_tabular_dataset` says the resource isn't queryable | Normal — only ~7.5% of the national catalog is | Use `read_tabular_resource` on the same `resource_id` |
| A PDF resource cannot be read | Not supported in v1 | None yet; 419 national-catalog resources are affected |
| Statistics server is slow on first call | The INS portal is slow and the dictionary is 2.3 MB | Set `TN_INS_CACHE_DIR` so it is fetched once, not per start |
| Remote mode refuses to start | `TN_MCP_TOKEN` unset or too short | `export TN_MCP_TOKEN=$(openssl rand -hex 32)` |

Still stuck? [`docs/06-runbooks/`](docs/06-runbooks/) has startup, smoke-test and
incident runbooks, and [open an issue](../../issues) with the stderr output.

---

## 12. Is it safe?

| Concern | Answer |
|---|---|
| Can it change government data? | **No.** No write operation exists in the code. |
| Does it need credentials? | **No.** The portals are public and keyless. |
| Does my data leave my machine? | Only your question's search terms, and only to the government portal being queried. There is no telemetry and no service of ours involved. |
| Can it fetch any URL? | **No.** Outbound hosts are allowlisted, even though resource URLs come from portal metadata and legitimately point at sibling portals. |
| Is portal data trusted? | **No.** Metadata, rows and downloaded files are treated as untrusted input, validated at the boundary, size-capped, and labelled with `PortalSourcedText` when text is altered. |
| Is TLS verification ever disabled? | **Never.** CI fails the build if a bypass appears anywhere in the tree. |
| Two portals have no HTTPS — is that hidden? | **No.** `www.openculture.gov.tn` and `dataportal.ins.tn` reset connections on port 443. Traffic to them is plaintext, the configuration must declare it deliberately, and every result carries a `PlaintextTransport` caveat. It is never a silent downgrade. |
| One portal has a broken certificate chain — how is that handled? | `*.data.gov.tn` presents the wrong Sectigo intermediate, so rustls cannot build the chain (unlike browsers, it does not chase AIA). We **pin the correct intermediate**, rather than skipping verification. |
| Remote deployments? | Bearer-token authentication is mandatory, tokens are compared in constant time, and there is no flag to turn it off. |

Threat model and controls in full:
[`docs/01-program/SECURITY-MODEL.md`](docs/01-program/SECURITY-MODEL.md).

---

## 13. Known limitations

The full list is in
[`KNOWN-LIMITATIONS.md`](docs/04-ops-reference/KNOWN-LIMITATIONS.md). The ones most
likely to affect you:

| Limitation | Detail |
|---|---|
| PDF resources are not readable | 419 on the national catalog alone |
| No arbitrary SQL | CKAN's `datastore_search_sql` returns HTTP 500 on data.gov.tn. Also the safer design. |
| `data.industrie.gov.tn` is down | Drupal 7 with a failed database. Its 280 datasets are reachable via the national catalog. |
| `registre.data.gov.tn` is nearly empty | 6 records, 3 of them test data |
| Spatial and temporal filters are sparse | `spatial_name` on ~1.8% of datasets, `spatial_level` ~7.2%, `temporal_frequency` ~21.7%. Any result using one carries a caveat saying how much of the catalog it excluded. |
| Interior-ministry and business-register portals | Unreachable from CI; no server built ([#33](../../issues/33), [#34](../../issues/34)) |

---

## 14. For developers

```sh
cargo check --workspace
cargo test --workspace
cargo test --workspace --doc
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
./scripts/check-docs.sh
```

| | |
|---|---|
| Toolchain | Pinned to 1.94 in `rust-toolchain.toml`; workspace MSRV **1.88** (set by `rmcp` 3.1) |
| Edition | 2024, resolver 3 |
| Lints | `unsafe_code = "forbid"`; `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` denied in production code |
| Protocol | MCP revision **2026-07-28**, via `rmcp` 3.1 |
| Layout | 11 library crates in `crates/`, 7 binaries in `servers/`, conformance suite in `tests/conformance/` |

**Live portal tests** are feature-gated and excluded from default CI, because several
portals are measurably flaky and would produce false failures:

```sh
cargo test -p tn-ckan-server --features live-tests --test culture_live -- --ignored --nocapture
cargo test -p tn-ckan-server --features live-tests --test resource_map_live -- --ignored --nocapture
cargo test -p tn-ins-client  --features live-tests --test observations_live -- --ignored --nocapture
```

Run `resource_map_live` before a release and whenever a culture tool starts returning
nothing — it revalidates the pinned column names against the live portal and names the
file to edit when one drifts.

Contributing: [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

## 15. Documentation map

| Start here | For |
|---|---|
| [`docs/00-index/DOCS-INDEX.md`](docs/00-index/DOCS-INDEX.md) | Map of every document |
| [`docs/07-reference/RECON-2026-08.md`](docs/07-reference/RECON-2026-08.md) | **Measured portal facts — read before trusting any endpoint claim** |
| [`docs/02-server-specs/`](docs/02-server-specs/) | Per-portal specifications |
| [`docs/01-program/ARCHITECTURE.md`](docs/01-program/ARCHITECTURE.md) | Shared architecture |
| [`docs/01-program/SECURITY-MODEL.md`](docs/01-program/SECURITY-MODEL.md) | Threat model and controls |
| [`docs/01-program/COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md) | Protocol version, and what counts as a breaking change |
| [`docs/04-ops-reference/DEPLOYMENT.md`](docs/04-ops-reference/DEPLOYMENT.md) | Installing, and remote mode |
| [`docs/04-ops-reference/OBSERVABILITY.md`](docs/04-ops-reference/OBSERVABILITY.md) | Logs, metrics, portal-drift alerts |
| [`docs/04-ops-reference/RELEASE.md`](docs/04-ops-reference/RELEASE.md) | Cutting a release, and verifying one |
| [`docs/06-runbooks/`](docs/06-runbooks/) | Startup, smoke tests, troubleshooting, incidents |
| [`docs/MCP-Server-Engineering-Handbook.md`](docs/MCP-Server-Engineering-Handbook.md) | How these servers are built, and why |

---

## 16. All the links

### Learning MCP

| Link | What it is |
|---|---|
| [modelcontextprotocol.io](https://modelcontextprotocol.io/) | The official MCP site — start here |
| [Specification](https://modelcontextprotocol.io/specification) | The protocol itself |
| [Example servers](https://github.com/modelcontextprotocol/servers) | Other MCP servers to try |
| [Anthropic's MCP docs](https://docs.anthropic.com/en/docs/mcp) | Using MCP with Claude |

### AI apps that speak MCP

| App | Download | Config |
|---|---|---|
| Claude Desktop | [claude.ai/download](https://claude.ai/download) | Settings → Developer → Edit Config |
| Claude Code | [claude.com/claude-code](https://claude.com/claude-code) | `claude mcp add` |
| Cursor | [cursor.com](https://cursor.com/) | Settings → MCP |

### The data sources

| Portal | Link |
|---|---|
| National open data catalog | https://catalog.data.gov.tn |
| Agriculture, water, fisheries | https://catalog.agridata.tn |
| Transport | https://catalogue-data.transport.tn |
| Culture | http://www.openculture.gov.tn |
| National Institute of Statistics | http://dataportal.ins.tn |
| INS API documentation | http://dataportal.ins.tn/en/Api |
| Ministry of Environment | https://www.environnement.gov.tn/open-data |

### This project

| Link | What it is |
|---|---|
| [Issues](../../issues) | Bugs, requests, and the remaining roadmap |
| [Releases](../../releases) | Binaries, checksums, SBOM, build provenance |
| [`CHANGELOG.md`](CHANGELOG.md) | What changed, when |
| [`SECURITY.md`](SECURITY.md) | Reporting a vulnerability |

---

## Licence

Apache-2.0. See [`LICENSE`](LICENSE).

The data itself belongs to the Tunisian government agencies that publish it, under their
own licences — most commonly *Licence Ouverte / Open Licence*. Each dataset's licence is
returned by `get_dataset_metadata`.

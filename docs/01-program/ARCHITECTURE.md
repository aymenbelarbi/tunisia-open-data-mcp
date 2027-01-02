# Architecture overview

What do the ten programs share, and what differs from one source to the next? This page
answers that for a contributor. Each property can be checked, and where a test checks it, the
test is named.

![A person asks an AI assistant. The assistant calls the programs of this family, which only read. They ask four kinds of public source over HTTPS, or HTTP for the two that offer nothing else: open-data portals, publishers of files, international statistics, and maps and grids. In OAuth mode an authorization server gives the program its public keys.](../assets/diagrams/system-context.svg)

| To find | Read |
|---|---|
| Which crates, programs and tools exist | [`repo-architecture.md`](../05-architecture/repo-architecture.md), generated from the tree |
| What each source is and what this project does with it | [`../02-server-specs/`](../02-server-specs/), twenty-one documents |
| Why four of those sources have no program | [`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) |

## The problem

43 sources are read. They speak in seven ways, and several answer only some of the time.

| Kind of source | How it is read | How many |
|---|---|---|
| CKAN portal | its interface, the Action API; the culture catalogue by its open pages | 5 |
| INS statistics portal | plain XML over HTTP | 1 |
| Ministry portal without an API | HTML pages, and the workbooks they link | 2 |
| Publisher of files | workbooks, PDF reports, tables and posts on its own site | 7 |
| International statistics | the JSON interfaces of Eurostat and UN Comtrade | 2 |
| Map service | points, lines and areas as GeoJSON, from seven bodies | 7 |
| Grid file | one number for each square of ground, read from a few bytes of the file | 17 |
| List of outlines or of coast segments | recorded inside the program, so the source is not asked | 2 |

One program also answers without asking. `tn-geo-mcp` carries the units of the 2024 census and the outlines of
the delegations inside it ([below](#the-program-for-geography)).

The transport portal has not answered since 2026-10-12, two portals serve no HTTPS, one sends
a broken certificate chain, and eight sites answered only inside Tunisia on 2027-01-01
([measurements](../04-ops-reference/PORTAL-MATRIX.md)).

A model that asks a question should not have to know any of that. So every source answers in
one shape, and each answer says where it differs.

## What is identical in all ten programs

![Each of the ten programs is served by one of six server implementations. The bundled tn-opendata-mcp and the four single-portal programs are served by tn-ckan-server. tn-ins-mcp is served by the server in tn-ins-client. tn-interieur-mcp and tn-environnement-mcp are served by two servers in tn-html-crawl, tn-publications-mcp by the one in tn-publications, and tn-geo-mcp by the one in tn-geo-server. All six share the same dispatch, result envelope and transport entry point, and those that ask a portal do it only through the tn-http client.](../assets/diagrams/server-implementations.svg)

| What is shared | Where it lives | Why it matters |
|---|---|---|
| Protocol version `2026-07-28` | `ServerIdentity` in `tn-mcp-common` | The version claimed is set here and not taken from the SDK, so an update of the SDK cannot change it. `identity.rs` asserts it |
| One form of answer, one list of caveats | `ResultEnvelope` and `Caveat` in `tn-mcp-common` | Seven caveats, each a condition measured in these sources. A model learns to read them once |
| One list of errors | `ToolErrorKind` in `tn-mcp-common` | Nine kinds. Each says whether trying again can help |
| One dispatch | `tn_mcp_common::dispatch` | Every call gets metrics, a `call_id` and a limit on the size of its answer |
| One way onto the wire | `tn_mcp_remote::run` | stdio or Streamable HTTP, chosen by `Transport::from_env` |
| One HTTP client | `tn-http` | Host allowlist, pinned TLS intermediates, rate and retry per host. Nothing else opens a connection to a source |
| Read-only | everywhere | There is no write operation to switch off. `tests/conformance/tests/read_only.rs` checks it |

Every answer has this form, whatever the source:

![A class diagram. A ResultEnvelope has the data, one Provenance, and lists of caveats, warnings and field classes. The Provenance names the portal, the address, the time the data was retrieved and, where it matters, the way it came, and holds the SourceTerms: producer, licence, update date, period and register entries. A Caveat is one of seven kinds.](../assets/diagrams/result-envelope.svg)

And every failure is one of nine kinds:

![A tree of the nine error kinds. Two are protocol errors: unknown tool and internal. Seven are tool errors that a model can read and act on: invalid arguments, portal unavailable, not found, unsupported resource, host not allowed, budget exceeded and upstream rejected.](../assets/diagrams/tool-error-kinds.svg)

## What varies by portal

Most of it is a value looked up by host or by `PortalId`:

| What varies | Where it is looked up |
|---|---|
| The protocol of the source | `tn-ckan-client`, `tn-ins-client`, `tn-html-crawl`, `tn-publications` |
| The portal profile | `PortalProfile::of`: dataset counts, DataStore coverage, plaintext or not |
| Rate and retries | `RateProfile::for_host` and `RetryPolicy::for_host`, each with its evidence beside it. A test fails for a host that no program contacts |
| TLS | `TlsProfile::for_host`: a pinned intermediate where the chain is broken, HTTP where there is no HTTPS, the default elsewhere |
| Pinned resource maps | `crates/tn-ckan-server/resources/{openculture,transport}.toml`, committed and checked by a live test |

The rest is code that names one portal: a task tool is bound to the portal it reads, one table
says which tools a server lists, and one function recognises the portal a copied dataset came
from.

### Where a new CKAN portal is added

A new CKAN portal touches each place below. `tests/conformance/tests/portal_places.rs`
fails when a source file names a CKAN portal outside its tests and is missing from this
table, and when a file or a name in the table no longer exists.

| Place | What it holds | What a new portal adds |
|---|---|---|
| `crates/tn-ckan-server/src/profile.rs` | `PortalId` and `PortalProfile::of` | A variant, its entry in `PortalId::ALL` and its name; a profile with the base address, the dataset count and the date it was counted, and the measured DataStore coverage |
| `crates/tn-http/src/allowlist.rs` | `API_HOSTS` and `RESOURCE_HOSTS` | Its API host, and every host its files are downloaded from |
| `crates/tn-http/src/rate.rs` | `RateProfile::for_host` | Its request rate with the evidence for it. A host with no entry gets the conservative default |
| `crates/tn-http/src/retry.rs` | `RetryPolicy::for_host` | A retry budget of its own, only if the default does not suit it |
| `crates/tn-http/src/tls.rs` | `TlsProfile::for_host` | A profile, only if its certificate chain does not verify against the platform store or it serves no HTTPS |
| `crates/tn-http/src/relay.rs` | `NEVER_RELAYED` | An entry with the reason, only if the relay in Tunisia may not read it. Every other Tunisian host of the lists is read by the relay when a program cannot reach it ([ADR-0039](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md)) |
| `crates/tn-relay/src/robots.rs` | `RECORDED` | What its robots file says, read from inside Tunisia, with the day. A test compares this table with the hosts that the relay reads |
| `crates/tn-mcp-common/data/reuse-conditions.json` | The reuse conditions each result carries | An entry for its hosts |
| `crates/tn-ckan-server/src/server.rs` | `PORTAL_TOOLS` | Each task tool that can answer only from this portal, so that a server without the portal does not list the tool |
| `crates/tn-ckan-server/src/catalog.rs` | `harvested_from` | Its hosts, if the national catalog holds copies of its datasets |
| `crates/tn-ckan-server/src/agri.rs`, `crates/tn-ckan-server/src/climate.rs`, `crates/tn-ckan-server/src/places.rs`, `crates/tn-ckan-server/src/taxi.rs` | The task tools; each names its portal as `PortalId` | A module for its own task tools, if it has any |
| `crates/tn-ckan-server/resources/openculture.toml`, `crates/tn-ckan-server/resources/transport.toml` | The pinned resource maps | A map of its own, if a task tool reads pinned resources |
| `servers/tn-agridata-mcp/src/main.rs`, `servers/tn-openculture-mcp/src/main.rs`, `servers/tn-transport-mcp/src/main.rs`, `servers/tn-datagovtn-mcp/src/main.rs` | One program per portal, each a call to `run_binary` | A program of its own, if people would install it alone. The bundle `tn-opendata-mcp` serves `PortalId::ALL` and needs no change; the Humanitarian Data Exchange is read only there |
| `tests/conformance/src/lib.rs` | `SINGLE_PORTAL_BINARIES` | The new program's name |
| `tests/conformance/tests/common/mod.rs` | `BINARIES` | The new program and its portal |
| `tests/conformance/tests/protocol.rs` | `LIST_BUDGET` | The size budget of the new program's tool list |
| `tests/conformance/golden/single-portal-surface.txt` | The tool names each single-portal program lists | The new program's tools, with golden files beside it under `tool-schemas/` and `instructions/` |

## The six server implementations

They differ in what each one holds in memory:

| Implementation | Programs | What it holds |
|---|---|---|
| `tn-ckan-server` | `tn-opendata-mcp` and four programs for one portal each, for debugging | Parsed spreadsheets. Searches and row queries hold nothing between calls |
| The server in `tn-ins-client` | `tn-ins-mcp` | The catalogue (67 KB) and the indicator dictionary (2.3 MB). With `TN_INS_CACHE_DIR` the catalogue also goes to disk. The program ships the catalogue recorded on 2026-08-02, for when the portal does not answer |
| The interior server in `tn-html-crawl` | `tn-interieur-mcp` | An index of the datasets, and pages. The portal has no API, so the index does the work |
| The environment server in `tn-html-crawl` | `tn-environnement-mcp` | The list of workbooks, and the parsed ones |
| The server in `tn-publications` | `tn-publications-mcp` | The addresses of files, the lists of documents, parsed tables and the text of documents |
| `tn-geo-server` | `tn-geo-mcp` | The list of administrative units and the outlines of the delegations, compiled into the program. The layers of places it has read, for a day, or an hour where they are events. Parts of grid files, for a day |

They share one cache policy: one owner, complete values only, and an age that is always shown
([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md)).

The five CKAN portals differ only by profile, so one crate serves them all. The geography has a
crate without tools, `tn-geo`, because the place tools of `tn-ckan-server` measure distances with it
too; its server is `tn-geo-server`. Each of the other servers has one user, so its tools stay in the
crate of its client.

### The program for publishers of files

`tn-publications-mcp` reads public bodies that put workbooks, PDF reports and tables on their
own sites ([ADR-0025](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md)).
Its crate has one adapter per publisher
([design](../05-architecture/publications-program.md)).

| Publisher | What is read |
|---|---|
| Ministry of Finance | six yearly workbooks, a monthly bulletin in PDF, the text of laws, reports and debt brochures |
| Energy ministry | the monthly report, as tables and as text, and the yearly balances |
| Agriculture observatory | wholesale food prices of each month, daily rainfall reports |
| Central Bank | nine tables of rates, reserves and debt |
| Public procurement | tenders and their results |
| Statistics institute, its own site | foreign trade by product and country, the census and a survey as text |
| Eurostat, UN Comtrade | trade with Tunisia as its partners recorded it |
| Water observatory | monthly alerts on water cuts, from an association |

### The program for geography

`tn-geo-mcp` turns the name of a place into its official code, a point into the unit that holds it, and a
point, a unit or a name into the schools, permits or earthquakes that are there, and a point into its height, rain or soil
([ADR-0033](../05-architecture/decisions/ADR-0033-geography-crates-program-and-tools.md)). The
units are answered from two tables that a script records from the publishers' files
([runbook](../06-runbooks/geo-data.md)). Each keeps the publisher, the address, the edition and the
checksum of its file, and every answer names them.

| Table | Whose | What it holds |
|---|---|---|
| `crates/tn-geo/data/divisions.tsv` | the statistics institute | the governorates, delegations and sectors of the 2024 census, with codes and names in French and Arabic |
| `crates/tn-geo/data/delegations.tsv` | the World Bank | an outline of each delegation, for illustration and not the legal limit ([ADR-0038](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md)) |

The tables are in the program because no publisher answers such a question one unit at a time, and the
files together are small enough to compile in
([ADR-0032](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md)).

Places are read from their publishers when somebody asks. Two tables say what is read:

| Table | What it holds |
|---|---|
| `crates/tn-geo/data/sources.toml` | each source: publisher, terms, edition, the line to cite, and whether a Tunisian public body answers for it |
| `crates/tn-geo-server/resources/features.toml` | each layer: its address, its columns, what it covers, and what is left out |

A new layer is a row in each and no new code, as long as it is a file in a known format or a service that answers
GeoJSON ([steps](../06-runbooks/resource-map.md#a-layer-of-places)).

Values at a point are read out of grids: heights, rain, water, plants, soil, people and land cover. A grid of the country can
have gigabytes, so the program works out which bytes hold the cell and asks for those. `tn-geo-grid` reads the format and
knows no network, `tn-http` fetches, and `crates/tn-geo-server/resources/grids.toml` says where each layer is and what its
numbers mean ([picture](../02-server-specs/MCP-21-geography-21.md#how-a-value-of-a-grid-is-read),
[steps to add one](../06-runbooks/resource-map.md#a-layer-of-a-grid)).

Several sources can often answer one question about a place, such as its rain or its height. `get_geographic_evidence` chooses
between them by rules that stand in code and in `crates/tn-geo/data/indicators.toml`, and says what it chose, what it
compared and what it left out. [The design](../05-architecture/geo-design.md) has those rules and their pictures.

## What the design leaves out

| Left out | How you can check it |
|---|---|
| Microservices | One process per program. `tn-opendata-mcp` reads five portals from one process, so its error can name another portal to try. The caller makes that second call ([failure semantics](COMPATIBILITY.md#failure-semantics)) |
| Tools registered while running | Every tool is a typed `#[tool]`. The list is a committed golden file, so a renamed tool shows in review |
| Domain code that depends on the MCP SDK | `agri.rs`, `climate.rs`, `places.rs` and `taxi.rs` never name `rmcp`, and neither does the crate `tn-geo`. In `tn-ckan-server` only `server.rs`, and one test in `registry.rs`, do |
| State tied to a transport | A server value is built per session. What a tool returns does not depend on how the request came |

## Related documents

| Question | Document |
|---|---|
| What is in the tree, exactly? | [`repo-architecture.md`](../05-architecture/repo-architecture.md) (generated) |
| What may depend on what? | [`crate-boundaries.md`](../05-architecture/crate-boundaries.md) |
| How does it get on a wire? | [`TRANSPORTS.md`](./TRANSPORTS.md) |
| What is untrusted, and what is done about it? | [`SECURITY-MODEL.md`](./SECURITY-MODEL.md) |
| What does a portal do today? | [`../07-reference/RECON-2026-08.md`](../07-reference/RECON-2026-08.md), then [`../07-reference/REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) |

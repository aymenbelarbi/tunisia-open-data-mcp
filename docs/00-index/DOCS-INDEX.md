# Documentation index

This is the one list of the project's documents. Every Markdown file under `docs/`, and the
repository files a reader opens beside them, appears in exactly one table below. The groups
are the ones the [README](../../README.md#documentation) uses, by what the reader wants to
do: ask questions, run a server for other people, check it before you rely on it, know a source
and its data, understand how it is built, or change the code. A document sits in the same group
in both places, and the build fails when the two disagree, when a file under `docs/` is
missing from this index, or when a link here points at nothing. The last section lists the
documents removed on 2026-12-19 and the command that prints each one from git history.

![Six reasons to read the documentation, each with its documents. To ask questions through an assistant: the user guide, the tool reference, known limitations and troubleshooting. To run a server for other people: deployment, operations, observability, data handling and the runbooks. To check that it is safe: the security policy, the security model and the threat model. To know a portal and its data: the portal matrix, the server specifications, the reference data and the dated evidence. To understand how it is built: architecture, transports, the crate documents and the decision records. To change the code: contributing, the testing strategy, the local gate and the release documents.](../assets/diagrams/documentation-map.svg)

## Ask questions

| Document | What it answers |
|---|---|
| [`README.md`](../../README.md) | What the project is, how to install and connect a server, and where to read more. |
| [`USER-GUIDE.md`](../04-ops-reference/USER-GUIDE.md) | What MCP is, why the servers read files, and one question followed through a recorded session. |
| [`TOOL-REFERENCE.md`](../04-ops-reference/TOOL-REFERENCE.md) | Every tool by server: what it does, its arguments and limits, what results carry, paging and failures. |
| [`QUERY-CAPABILITIES.md`](../01-program/QUERY-CAPABILITIES.md) | The filter, sort, projection, range, paging and search each tool offers, and its caps. |
| [`KNOWN-LIMITATIONS.md`](../04-ops-reference/KNOWN-LIMITATIONS.md) | Measured portal defects, coverage gaps and unavailable portals, each with the date it was measured. |
| [`troubleshooting.md`](../06-runbooks/troubleshooting.md) | A symptom a user or operator sees, and how to fix it. |
| [`BUNDLES.md`](../04-ops-reference/BUNDLES.md) | How to install a server from one MCP Bundle file, build one, and how a bundle is checked. |
| [`TABLE-PREVIEW.md`](../04-ops-reference/TABLE-PREVIEW.md) | The table an MCP Apps client shows for `read_tabular_resource`: what it shows and cannot do. |
| [`LAUNCH-FILM.md`](../07-reference/LAUNCH-FILM.md) | What the launch film of version 1.0.0 shows, which replies in it are real, and how to render it again. |
| [`examples/README.md`](../../examples/README.md) | Which client configuration, hand-sent request or prompt each examples folder holds. |
| [`examples/claude-desktop/README.md`](../../examples/claude-desktop/README.md) | Where the Claude Desktop configuration file goes on each operating system. |
| [`examples/claude-code/README.md`](../../examples/claude-code/README.md) | The `claude mcp add` line, the three scopes, and how to check and remove the server in Claude Code. |
| [`examples/cursor/README.md`](../../examples/cursor/README.md) | Where the Cursor configuration file goes, for one project or every project. |
| [`examples/generic-stdio/README.md`](../../examples/generic-stdio/README.md) | The one entry any other stdio client needs to start a server. |
| [`examples/cli/README.md`](../../examples/cli/README.md) | Requests to send from a terminal, to tell a server fault from a client fault. |
| [`examples/hosted/README.md`](../../examples/hosted/README.md) | One server on a host you control, behind a proxy, reached by a remote client. |
| [`examples/prompts/flagship-path.md`](../../examples/prompts/flagship-path.md) | The common path: find a dataset, see it is not row-queryable, read the spreadsheet anyway. |

## Run a server for other people

| Document | What it answers |
|---|---|
| [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md) | How to install the servers, configure them, and run one in remote mode. |
| [`hosting/README.md`](../04-ops-reference/hosting/README.md) | Where to host a server: what each place costs, what was tested, which guide to follow, and a table of faults. |
| [`hosting/CONTAINER-IMAGE.md`](../04-ops-reference/hosting/CONTAINER-IMAGE.md) | The container image: what is in it, how to build it for x86 and ARM, push it and check it. |
| [`hosting/DOCKER-COMPOSE.md`](../04-ops-reference/hosting/DOCKER-COMPOSE.md) | Hosting guide: Docker Compose on one Linux machine, with Caddy or nginx. |
| [`hosting/AWS-LAMBDA.md`](../04-ops-reference/hosting/AWS-LAMBDA.md) | Hosting guide: AWS Lambda with the Lambda Web Adapter. |
| [`hosting/GOOGLE-CLOUD-RUN.md`](../04-ops-reference/hosting/GOOGLE-CLOUD-RUN.md) | Hosting guide: Google Cloud Run. |
| [`hosting/MODAL.md`](../04-ops-reference/hosting/MODAL.md) | Hosting guide: Modal, and why a Modal Server and not a web function. |
| [`hosting/RENDER.md`](../04-ops-reference/hosting/RENDER.md) | Hosting guide: a trial on Render's free service. |
| [`hosting/ORACLE-DOCKER.md`](../04-ops-reference/hosting/ORACLE-DOCKER.md) | Hosting guide: Oracle's Always Free ARM machine with Docker Compose. |
| [`hosting/ORACLE-OKE.md`](../04-ops-reference/hosting/ORACLE-OKE.md) | Hosting guide: Oracle Kubernetes Engine with one free worker. |
| [`hosting/SELF-HOSTING.md`](../04-ops-reference/hosting/SELF-HOSTING.md) | Hosting at home: hardware, reachability, names, and which guide to follow. |
| [`hosting/K3S.md`](../04-ops-reference/hosting/K3S.md) | Hosting guide: K3s. |
| [`hosting/MICROK8S.md`](../04-ops-reference/hosting/MICROK8S.md) | Hosting guide: MicroK8s on Ubuntu. |
| [`hosting/TALOS.md`](../04-ops-reference/hosting/TALOS.md) | Hosting guide: Talos Linux, with a tunnel. |
| [`hosting/CLOUDFLARE-TUNNEL.md`](../04-ops-reference/hosting/CLOUDFLARE-TUNNEL.md) | A public HTTPS address without an open port. |
| [`OPERATIONS.md`](../04-ops-reference/OPERATIONS.md) | Standing practice after deployment: day-to-day checks, caches, startup, failures and maintenance. |
| [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md) | What the servers log, which metrics they keep, and the portal-drift signals they emit. |
| [`DATA-HANDLING.md`](../04-ops-reference/DATA-HANDLING.md) | What the servers keep, log and cache by data class, and what the operator must provide. |
| [`PERFORMANCE.md`](../04-ops-reference/PERFORMANCE.md) | Every performance figure with its date, machine, method, budget and the test that holds it; what is not measured. |
| [`RESPONSE-SIZES.md`](../04-ops-reference/RESPONSE-SIZES.md) | Response bytes per tool and envelope part on the fixtures, and the command that regenerates them. |
| [`startup.md`](../06-runbooks/startup.md) | What a server does when it starts, and what to check when one will not come up. |
| [`smoke-tests.md`](../06-runbooks/smoke-tests.md) | Cheap live checks that each portal still behaves as documented, run outside the gate. |
| [`cache-refresh.md`](../06-runbooks/cache-refresh.md) | How each cache is refreshed, and what may be served while a refresh runs. |
| [`incident-response.md`](../06-runbooks/incident-response.md) | What to do when a server misbehaves in production, mostly because a portal drifted. |
| [`relay.md`](../06-runbooks/relay.md) | How to run `tn-relay` in Tunisia, so that programs abroad can read the sites that answer only there. |

## Check it before you rely on it

| Document | What it answers |
|---|---|
| [`SECURITY.md`](../../SECURITY.md) | How to report a vulnerability, what is in scope, and the known upstream weaknesses and accepted positions. |
| [`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md) | The security posture, each control, the test that holds it, and closed advisories. |
| [`STANDARDS.md`](../04-ops-reference/STANDARDS.md) | Each MCP standard or practice the servers meet, the test that proves it, and what is not proven or not done. |
| [`SPECIFICATION-COMPARISON.md`](../07-reference/SPECIFICATION-COMPARISON.md) | The servers read against the normative text of the MCP specification on 2026-12-22, statement by statement: what is met, what does not apply, and the 34 statements met in part or not met, each with what would close it. |
| [`OFFICIAL-CONFORMANCE-RUN.md`](../07-reference/OFFICIAL-CONFORMANCE-RUN.md) | The protocol's official conformance suite and the MCP Inspector run against the built programs: the counts, the baseline, what was found and fixed, and how to repeat it. |
| [`CLIENT-VERIFICATION.md`](../07-reference/CLIENT-VERIFICATION.md) | Which named client products were run against the servers, on which day, with what result. |
| [`SECOND-CLIENT-RUN.md`](../07-reference/SECOND-CLIENT-RUN.md) | The official Python and TypeScript SDK clients run against the built programs, and what the runs found. |
| [`HOSTED-CLIENT-CREDENTIALS.md`](../07-reference/HOSTED-CLIENT-CREDENTIALS.md) | Which hosted MCP clients accept a static header credential, and what the server needs. |
| [`ASSISTANT-QUESTIONS.md`](../07-reference/ASSISTANT-QUESTIONS.md) | Questions put to a real assistant: whether it found the right table and gave the right figure, and what changed as a result. |
| [`THREAT-MODEL.md`](../01-program/THREAT-MODEL.md) | Assets, threat actors, trust boundaries and abuse cases per capability, with control and test. |
| [`PERSONAL-DATA-REGISTER-2026-12-18.md`](../07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md) | Which portal datasets and columns may hold person-level data, from recorded fixtures; no legal conclusion. |
| [`PERSONAL-DATA-REGISTER-2026-12-28.md`](../07-reference/PERSONAL-DATA-REGISTER-2026-12-28.md) | The same question for the files of three more publishers, page text and hidden file properties included. |
| [`reuse-conditions-register.md`](../07-reference/reuse-conditions-register.md) | What each source states about reuse of its data, where it was read, and its review status. |
| [`GEO-LEGAL-QUESTIONS.md`](../07-reference/GEO-LEGAL-QUESTIONS.md) | Which questions on geographic data wait for a lawyer, and the text each turns on. |

## Know a source and its data

| Document | What it answers |
|---|---|
| [`PORTAL-MATRIX.md`](../04-ops-reference/PORTAL-MATRIX.md) | Each portal compared: platform, reachability, counts, and when each was last probed. |
| [`ENDPOINT-REFERENCE.md`](../04-ops-reference/ENDPOINT-REFERENCE.md) | The verified base URLs and endpoints, which tool calls which, and hosts that are not APIs. |
| [`MCP-01-data-gov-tn.md`](../02-server-specs/MCP-01-data-gov-tn.md) | The specification of the server for the national catalogue, data.gov.tn. |
| [`MCP-02-agridata-tn-2.md`](../02-server-specs/MCP-02-agridata-tn-2.md) | The specification of the server for the agriculture, water and fisheries portal. |
| [`MCP-03-ins-dataportal-3.md`](../02-server-specs/MCP-03-ins-dataportal-3.md) | The specification of the server for the national statistics institute, INS. |
| [`MCP-04-data-transport-tn-4.md`](../02-server-specs/MCP-04-data-transport-tn-4.md) | The specification of the server for the transport portal. |
| [`MCP-05-openculture-gov-tn-5.md`](../02-server-specs/MCP-05-openculture-gov-tn-5.md) | The specification of the server for the culture portal. |
| [`MCP-06-opendata-interieur-gov-tn-6.md`](../02-server-specs/MCP-06-opendata-interieur-gov-tn-6.md) | The specification of the server for the Interior ministry portal. |
| [`MCP-07-environnement-gov-tn-7.md`](../02-server-specs/MCP-07-environnement-gov-tn-7.md) | The specification of the server for the environment ministry's published files. |
| [`MCP-08-data-industrie-gov-tn-8.md`](../02-server-specs/MCP-08-data-industrie-gov-tn-8.md) | Why no server was built for the industry portal: the portal is dead. |
| [`MCP-09-registre-data-gov-tn-9.md`](../02-server-specs/MCP-09-registre-data-gov-tn-9.md) | Why no server was built for the public data inventory register: it holds almost nothing. |
| [`MCP-10-openbaladiati-10.md`](../02-server-specs/MCP-10-openbaladiati-10.md) | Why the municipal portal is parked: the domain no longer publishes municipal data. |
| [`MCP-11-finances-gov-tn-11.md`](../02-server-specs/MCP-11-finances-gov-tn-11.md) | The finance ministry's budget and debt workbooks: which files, how a year and its status are read, what is answered. |
| [`MCP-12-energiemines-gov-tn-12.md`](../02-server-specs/MCP-12-energiemines-gov-tn-12.md) | The energy ministry's monthly report and yearly balances: which files, what a report holds, what is answered as text. |
| [`MCP-13-onagri-nat-tn-13.md`](../02-server-specs/MCP-13-onagri-nat-tn-13.md) | The agriculture observatory's wholesale prices and daily rainfall: which months and days, how a file is read and checked, what is answered. |
| [`MCP-14-ins-tn-14.md`](../02-server-specs/MCP-14-ins-tn-14.md) | The statistics institute's own site: foreign trade by product and country, the files of the census of 2024 and of the household survey. |
| [`MCP-15-bct-gov-tn-15.md`](../02-server-specs/MCP-15-bct-gov-tn-15.md) | The Central Bank's tables: exchange and interest rates, external payments, external debt, and how the export is read. |
| [`MCP-16-marchespublics-gov-tn-16.md`](../02-server-specs/MCP-16-marchespublics-gov-tn-16.md) | Public tenders and their results: what is given, and why a person who won is not named. |
| [`MCP-17-watchwater-tn-17.md`](../02-server-specs/MCP-17-watchwater-tn-17.md) | Water cuts that citizens reported, month by month: what the figures count and what they do not. |
| [`MCP-18-isie-tn-18.md`](../02-server-specs/MCP-18-isie-tn-18.md) | Election results: which reports exist, and why no program reads them. |
| [`MCP-19-humanitarian-data-exchange-19.md`](../02-server-specs/MCP-19-humanitarian-data-exchange-19.md) | The Tunisian datasets of the Humanitarian Data Exchange: what is read, how it differs from the government's catalogues, what is left out. |
| [`MCP-20-partner-trade-records-20.md`](../02-server-specs/MCP-20-partner-trade-records-20.md) | What Eurostat and UN Comtrade recorded of the trade with Tunisia, and how the records are kept apart. |
| [`MCP-21-geography-21.md`](../02-server-specs/MCP-21-geography-21.md) | The geography program: which units and outlines it carries, how a point gets its delegation, and what it never answers. |
| [`DATA-MODEL-REFERENCE.md`](../04-ops-reference/DATA-MODEL-REFERENCE.md) | The data shapes the portals return and the domain models built from them. |
| [`value-conventions.md`](../07-reference/value-conventions.md) | Per result family: types, nulls, number and date reading, units, each tied to code. |
| [`value-states.md`](../07-reference/value-states.md) | The five value states, which code emits each, and the fixture that shows it. |
| [`glossary.md`](../07-reference/glossary.md) | The interface's own vocabulary: each enumerated output value, its field and defining document. |
| [`gazetteer.md`](../07-reference/gazetteer.md) | The governorate gazetteer: its file, columns, code sources, scope, and how to update it. |
| [`crosswalk.md`](../07-reference/crosswalk.md) | How two institutions' words relate, with evidence and a reviewed or unresolved status. |
| [`fold-rules.md`](../07-reference/fold-rules.md) | The comparison rules of `fold`: each normalisation and letter rule, lossless or lossy. |

### Dated evidence

Records of what was observed on a date. They are not maintained; the documents above carry
the current facts.

| Document | What it answers |
|---|---|
| [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md) | What each portal answered when first probed live in August 2026, with commands. |
| [`REVERIFY-2026-08-17.md`](../07-reference/REVERIFY-2026-08-17.md) | Which dead, empty or no-API claims of the reconnaissance held when re-tested on 2026-08-17. |
| [`REVERIFY-2026-12-11.md`](../07-reference/REVERIFY-2026-12-11.md) | The portal facts re-measured on 2026-12-11, and the weekly drift runs tabulated. |
| [`REVERIFY-2026-12-21.md`](../07-reference/REVERIFY-2026-12-21.md) | What every portal answered on 2026-12-21, the date of version 1.0.0: counts, publisher update dates, licence tallies, and the two portals that did not answer. |
| [`RECON-2026-12-27.md`](../07-reference/RECON-2026-12-27.md) | What three publishers of files answered on 2026-12-27 and after: the finance ministry, the energy ministry and the agriculture observatory. |
| [`RECON-2027-01-01.md`](../07-reference/RECON-2027-01-01.md) | What the sources planned after those three answered on 2027-01-01 and after, beginning with the international publishers. |
| [`GEO-BOUNDARY-CHECK-2027-01-02.md`](../07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md) | How far the recorded outlines of delegations agree with the positions of schools and with the city of Sousse. |
| [`GEO-LAYER-QUALITY-2027-01-02.md`](../07-reference/GEO-LAYER-QUALITY-2027-01-02.md) | Which layers of places exist, which are read, and how many records of each have a position that can be used. |
| [`GEO-GRID-CHECK-2027-01-02.md`](../07-reference/GEO-GRID-CHECK-2027-01-02.md) | The number each grid gives at eight places, by this program and by GDAL, what a series of months costs, and which grids are not read and why. |
| [`GEO-DATA-QUALITY.md`](../07-reference/GEO-DATA-QUALITY.md) | How whole and how old each map, grid and recorded table is, which errors are known, and what the tools do about them. |
| [`GEO-USE-CASE-GAPS-2027-01-02.md`](../07-reference/GEO-USE-CASE-GAPS-2027-01-02.md) | What five real questions on places could not be answered with, and which Tunisian source would close each gap. |
| [`GEO-RECON-2027-01.md`](../07-reference/GEO-RECON-2027-01.md) | Which geographic sources on Tunisia answer, what they hold, on which terms, and what each robots file says. |
| [`REVERIFY-2027-01-01.md`](../07-reference/REVERIFY-2027-01-01.md) | Which sources answered a network in Tunisia on 2027-01-01, and which answered abroad. |
| [`WAYS-IN-2027-01-02.md`](../07-reference/WAYS-IN-2027-01-02.md) | Which portals the weekly live run reached since October 2026, and which routes the robots files of the three catalogues leave open. |

## Understand how it is built

| Document | What it answers |
|---|---|
| [`ARCHITECTURE.md`](../01-program/ARCHITECTURE.md) | What every server has in common, what varies by portal, and why. |
| [`TRANSPORTS.md`](../01-program/TRANSPORTS.md) | The stdio and Streamable HTTP contract, and what is left to the layer underneath. |
| [`COMPATIBILITY.md`](../01-program/COMPATIBILITY.md) | What the project promises not to break: protocol versions, tool contracts, clients, MSRV. |
| [`crate-boundaries.md`](../05-architecture/crate-boundaries.md) | Which folder and crate a thing belongs in, and why the shared crates are as they are. |
| [`dependency-matrix.md`](../05-architecture/dependency-matrix.md) | Which crate may depend on which, and what the `mcp` feature switches. |
| [`repo-architecture.md`](../05-architecture/repo-architecture.md) | The crates, binaries, tools, tests, scripts and workflows, regenerated from the tree. |
| [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md) | Where state lives, and what callers are told about the age of what they get. |
| [`parser-worker.md`](../05-architecture/parser-worker.md) | How legacy XLS and PDF files are parsed in a worker process, killed, and memory-capped. |
| [`geo-design.md`](../05-architecture/geo-design.md) | How the geography program picks a source, when it reads a second one, what it compares and how it says how sure an answer is. |
| [`publications-program.md`](../05-architecture/publications-program.md) | How the program for publishers of files finds an issue, reads it and answers with a cell, and what it does when it cannot. |
| [`ins-request-checks.md`](../05-architecture/ins-request-checks.md) | How an INS answer is checked against what was asked before it is returned. |

### Decision records

| Document | What it answers |
|---|---|
| [`decisions/README.md`](../05-architecture/decisions/README.md) | How decision records work here, which records exist, their status, and which questions are open. |
| [`ADR-0001`](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md) | What the product is, and which operating modes are supported. |
| [`ADR-0002`](../05-architecture/decisions/ADR-0002-canonical-data-model-and-semantic-layer.md) | Whether there is a canonical data model, and how far normalisation goes. |
| [`ADR-0003`](../05-architecture/decisions/ADR-0003-multilingual-text-and-tunisian-reference-data.md) | How multilingual text and Tunisian reference data are handled. |
| [`ADR-0004`](../05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md) | Which provenance, quality, freshness and usage-rights fields a result carries. |
| [`ADR-0005`](../05-architecture/decisions/ADR-0005-query-and-analytical-execution-model.md) | What queries the servers run themselves, and what they leave to the portal or client. |
| [`ADR-0006`](../05-architecture/decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md) | How results page, say whether they are complete, and fail. |
| [`ADR-0007`](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md) | How the remote edge identifies and authorises callers. |
| [`ADR-0008`](../05-architecture/decisions/ADR-0008-tenancy-entitlements-and-metering.md) | Whether there are tenants, entitlements or metering. |
| [`ADR-0009`](../05-architecture/decisions/ADR-0009-handling-untrusted-portal-content.md) | How untrusted portal content is handled before it reaches a model. |
| [`ADR-0010`](../05-architecture/decisions/ADR-0010-caching-persistence-and-history.md) | What is cached, whether anything persists, and why there is no history. |
| [`ADR-0011`](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) | How tool contracts are versioned, and which MCP features are adopted. |
| [`ADR-0012`](../05-architecture/decisions/ADR-0012-performance-objectives-and-benchmarking.md) | The performance objectives, the deadline, and how they are measured. |
| [`ADR-0013`](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md) | How personal data in relayed portal rows is treated. |
| [`ADR-0014`](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md) | Why a table preview page is served to clients that support MCP Apps. |
| [`ADR-0015`](../05-architecture/decisions/ADR-0015-multi-identifier-operations-and-per-call-caps.md) | Which operations take several identifiers, and the per-call caps. |
| [`ADR-0016`](../05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md) | The project's name, and the number each version carries since 2026-12-21. |
| [`ADR-0017`](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md) | The recorded INS catalogue that answers when the portal will not. |
| [`ADR-0018`](../05-architecture/decisions/ADR-0018-energy-figures-from-the-national-catalogue.md) | Energy figures come from the national catalogue; the energy ministry's own site is not read. |
| [`ADR-0019`](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md) | On loopback, a request whose origin is the server's own address is served; every other origin is listed or refused. |
| [`ADR-0020`](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) | A subscription is acknowledged with nothing and closed at once, and tool calls over stdio have a rate limit. Its decisions on pings and on the server's name are replaced by ADR-0023. |
| [`ADR-0021`](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md) | The remote edge has an OAuth 2.1 mode that accepts access tokens an authorization server issued for it; static tokens stay the other mode. |
| [`ADR-0022`](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md) | Over HTTP a client of a revision before `2026-07-28` works in a session; a `2026-07-28` request has none. |
| [`ADR-0023`](../05-architecture/decisions/ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md) | Over stdio a faulty line is answered, a program stops within a stated time after its input ends, and pings are sent; results name the server, metadata keys have a reverse DNS prefix, and the end of a subscription is announced. |
| [`ADR-0024`](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md) | Any public source about Tunisia that passes five tests is admitted, whoever publishes it. The answer names the kind of publisher and relays the terms of reuse it states, or that it states none. |
| [`ADR-0025`](../05-architecture/decisions/ADR-0025-one-program-for-publishers-of-files.md) | Publishers that put files on their own sites are read by one program, `tn-publications-mcp`, with one adapter per publisher and six tools, four of them in the first release. |
| [`ADR-0026`](../05-architecture/decisions/ADR-0026-tables-in-pdf-reports.md) | A table in a PDF report is read by the position of its numbers, checked against the totals and rates the publisher prints, and refused when a check fails or the layout is unknown. Names what is served as a table and what as text. |
| [`ADR-0027`](../05-architecture/decisions/ADR-0027-international-sources-link-or-read.md) | An international source is linked when its publisher runs a server of its own, and read here when it does not. Names which is which. |
| [`ADR-0028`](../05-architecture/decisions/ADR-0028-public-procurement.md) | Public tenders and results are read through the portal's own list. Companies are named; persons are not. |
| [`ADR-0029`](../05-architecture/decisions/ADR-0029-lines-of-trade-by-exact-key.md) | Trade is answered line by line, by exact product, country and month, from the institute's file, with no total. |
| [`ADR-0030`](../05-architecture/decisions/ADR-0030-geographic-questions.md) | Which geographic questions are answered, deferred and refused, and where a caller's position goes. |
| [`ADR-0031`](../05-architecture/decisions/ADR-0031-administrative-levels-and-editions.md) | Districts, governorates, delegations and sectors come from the census of 2024, and each answer names the edition. |
| [`ADR-0032`](../05-architecture/decisions/ADR-0032-recorded-geographic-data.md) | Reference geography is recorded, compiled into the program and refreshed by a release. |
| [`ADR-0033`](../05-architecture/decisions/ADR-0033-geography-crates-program-and-tools.md) | Which crates, which program and which tools geography has, and the one library it adds. |
| [`ADR-0034`](../05-architecture/decisions/ADR-0034-distance-extent-and-borders.md) | How distance is measured, where Tunisia ends, and what an answer says near a border. |
| [`ADR-0035`](../05-architecture/decisions/ADR-0035-several-sources-in-one-answer.md) | How an answer names several sources, each with its terms, and merges none. |
| [`ADR-0036`](../05-architecture/decisions/ADR-0036-what-a-geographic-answer-computes.md) | The four things a geographic answer may compute, and the five it may not. |
| [`ADR-0037`](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md) | What a robots file closes, when a site counts as unreachable, and when plain HTTP is allowed. |
| [`ADR-0038`](../05-architecture/decisions/ADR-0038-boundaries-of-delegations.md) | Whose outlines of governorates and delegations are used, and which words describe them. |
| [`ADR-0039`](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md) | In which order a site is asked directly, through a relay in Tunisia and from a dated copy, and what the relay never does. |
| [`ADR-0040`](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md) | How the culture catalogue is read without the interface its robots file closes, and how its list stays right. |

## Change the code

| Document | What it answers |
|---|---|
| [`CONTRIBUTING.md`](../../CONTRIBUTING.md) | The rules a change follows, the commands to run, and what a tool change touches. |
| [`CLAUDE.md`](../../CLAUDE.md) | The documentation layout, the writing and evidence rules, and which document wins a conflict. |
| [`TESTING-STRATEGY.md`](../01-program/TESTING-STRATEGY.md) | What is tested where, and what the opt-in live tests are for. |
| [`local-gate.md`](../06-runbooks/local-gate.md) | The local run that decides a merge, and what replaces each workflow. |
| [`after-pushing.md`](../06-runbooks/after-pushing.md) | The check to make before pushing, and what a local run cannot see. |
| [`RELEASE.md`](../04-ops-reference/RELEASE.md) | How a release is cut and how a downloaded archive is verified. |
| [`release-local.md`](../06-runbooks/release-local.md) | How to build, check and package a release without GitHub Actions. |
| [`OWNER-ACTIONS.md`](../01-program/OWNER-ACTIONS.md) | Every step that waits on the repository owner or a person they appoint, with what each unblocks. |
| [`resource-map.md`](../06-runbooks/resource-map.md) | How resource maps and column mappings are created, pinned and revalidated when they drift. |
| [`geo-data.md`](../06-runbooks/geo-data.md) | How the recorded list of administrative units and the outlines are rebuilt, checked and replaced by a new edition. |
| [`reach-ladder.md`](../06-runbooks/reach-ladder.md) | How to find out from which networks a site answers, before calling it unreachable. |
| [`fuzz/README.md`](../../fuzz/README.md) | How to fuzz the parsers that read portal bytes, and why. |
| [`fixtures/geo/README.md`](../../fixtures/geo/README.md) | The recorded map services and grids that the tests of the geography program read, and where each came from. |
| [`fixtures/publications/README.md`](../../fixtures/publications/README.md) | The publishers' files that the tests read, each with its checksum, and what was taken out of it. |
| [`fixtures/ins/README.md`](../../fixtures/ins/README.md) | Where each INS fixture came from: recorded from the portal or built by hand. |
| [`fixtures/offline/README.md`](../../fixtures/offline/README.md) | The hand-built files the loopback-portal tests serve, and what each is built from. |
| [`fixtures/tls/test-ca/README.md`](../../fixtures/tls/test-ca/README.md) | The throwaway CA that lets a test show the pinned-intermediate check failing. |
| [`CHANGELOG.md`](../../CHANGELOG.md) | What changed in each published version, and what is waiting in Unreleased. |
| [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md) | How participants are expected to behave, and how to report a problem. |
| [`DOCS-INDEX.md`](DOCS-INDEX.md) | Which document answers a question, and where each removed document can be read. |

## Removed documents

Removed on 2026-12-19 because they were superseded, duplicated, or about something that no
longer exists. Each stays readable in git history with the command shown.

| Path | Why it was removed | How to read it |
|---|---|---|
| `docs/05-architecture/audit-2026-12/` | The architecture audit of 2026-12-12: its findings became GitHub issues, its decisions the records above. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/05-architecture/audit-2026-12/README.md` (and the other files of the folder) |
| `docs/07-reference/AUDIT-2026-11-27.md` | The earlier audit; its roadmap issues are closed. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/07-reference/AUDIT-2026-11-27.md` |
| `docs/09-archive/` | Archived build notes nothing linked to. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/09-archive/` (lists the files) |
| `docs/MCP-Server-Engineering-Handbook.md` | A generic MCP handbook with unresolved citation markers, not about this product. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/MCP-Server-Engineering-Handbook.md` |
| `docs/00-index/Documentation-Tree-Summary.md` | A partial index; this file is the only index. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/00-index/Documentation-Tree-Summary.md` |
| `docs/00-index/00-MCP-FAMILY-MANIFEST.md` | A partial index; its rules are now stated in `CLAUDE.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/00-index/00-MCP-FAMILY-MANIFEST.md` |
| `docs/01-program/README.md` | A partial index of the program documents. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/01-program/README.md` |
| `docs/04-ops-reference/COMPATIBILITY.md` | A pointer to `docs/01-program/COMPATIBILITY.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/04-ops-reference/COMPATIBILITY.md` |
| `docs/07-reference/data-model-catalog.md` | A pointer to `DATA-MODEL-REFERENCE.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/07-reference/data-model-catalog.md` |
| `docs/07-reference/endpoint-catalog.md` | A pointer to `ENDPOINT-REFERENCE.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/07-reference/endpoint-catalog.md` |
| `docs/07-reference/portal-matrix.md` | A pointer to `PORTAL-MATRIX.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/07-reference/portal-matrix.md` |
| `docs/07-reference/limitation-log.md` | A duplicate log; every dated entry is in `KNOWN-LIMITATIONS.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/07-reference/limitation-log.md` |
| `docs/01-program/ROADMAP-TO-1.0.md` | The plan to the version then numbered 1.0.0, now 0.7.0, which was cut on 2026-12-18. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/01-program/ROADMAP-TO-1.0.md` |
| `docs/03-build-playbook/RUST-SHARED-CRATES.md` | Its crate table duplicated `repo-architecture.md`; the rest is in `crate-boundaries.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/03-build-playbook/RUST-SHARED-CRATES.md` |
| `docs/03-build-playbook/RESOURCE-MAP-WORKFLOW.md` | Moved, unchanged, to `docs/06-runbooks/resource-map.md`. | `git show dc93a5e7f23179e9263382849c72d782f0180015:docs/03-build-playbook/RESOURCE-MAP-WORKFLOW.md` |
| `CHANGELOG.md`, sections v0.6.0 to v0.1.0 | Versions prepared and never published. | `git show dc93a5e7f23179e9263382849c72d782f0180015:CHANGELOG.md` |

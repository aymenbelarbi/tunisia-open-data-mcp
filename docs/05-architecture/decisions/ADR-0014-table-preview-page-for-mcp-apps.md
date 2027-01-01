# ADR-0014: A table preview page for assistants that support MCP Apps

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-19 |
| Decided | 2026-12-19 by the AI agent working on this repository, on the owner's request of the same day for an MCP App; the owner can reverse it |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12. The nearest point is the one [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) left open: whether any client benefits from resources |
| Decision issue | [#445](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/445) Show the rows of `read_tabular_resource` as a table in assistants that support MCP Apps |

![The tool that reads a table returns the same rows to every client. A client that supports MCP Apps also shows one fixed page with those rows. The page can sort them and ask the assistant to open the source address. It cannot call a tool or load anything.](../../assets/diagrams/adr-0014-table-page.svg)

## Context and problem

`read_tabular_resource` returns the rows of a portal file: column names with an inferred type, up to 500 rows, the file's source address, its licence statement and any warnings. The result is text and JSON. A person who asks to see a file reads it only after the assistant has rewritten it as a table, and that rewriting is the assistant's work, not the server's.

MCP Apps is an extension of the protocol: a tool names a page, the server serves that page as a resource, and an assistant that supports the extension shows the page beside the tool result and hands it the result. On 2026-12-19 the owner asked for an MCP App in this product.

Two earlier decisions stand in the way. [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) decision 5 says "Tools only in v1" and declines resources. Decision 6 of the same record says what a capability beyond tools needs before it is declared: a recorded security decision on six named points, a row in the capability register of `docs/01-program/SECURITY-MODEL.md`, and a tripwire test.

The problem: whether to serve a page at all, for which tool, and under what limits, so that the read-only and untrusted-content guarantees of the product still hold.

## Decision drivers

- A person asking to see a file should see a table, with the values exactly as the server returned them.
- Nothing about the tool result may change for a client that does not support MCP Apps.
- The page must not become a second path for portal text to act on the model or the user.
- The page must work with no network access: an assistant shows it in a frame that blocks every other origin by default.
- The capability rule of ADR-0011 decision 6 is met in the same change, not afterwards.

## Constraints and requirements

- A server reaches a portal only through `tn-http`, read-only. A page must not add a way to reach one.
- Portal text is untrusted ([ADR-0009](ADR-0009-handling-untrusted-portal-content.md)).
- Rows are relayed as the portal published them ([ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md)); a page shows the same rows and adds no filtering.
- The tool list has a size ceiling (`tests/conformance/tests/protocol.rs`), so each addition to a description is paid for by every client.
- No assistant was available to this work: what can be checked is the page against the MCP Apps SDK's own host code in a headless browser.

## Options considered

| Option | What it means | Taken |
|---|---|---|
| A. Stay with text results | Nothing changes and ADR-0011 decision 5 stays whole. The person keeps reading whatever table the assistant writes from the JSON | no |
| B. One display-only page for `read_tabular_resource` | One static page, compiled into the program, shown for one tool. It displays the rows it is handed, sorts the rows shown, and can ask the assistant to open the file's source address. It calls no tool and loads nothing from any origin. Cost: the `resources` capability is declared by the programs that list the tool, the tool's description grows by one sentence, and about 278 kB of page is added to each of those programs. A third-party JavaScript file is vendored and must be kept current by hand | **yes** |
| C. Pages for more tools | Search results, transport stops on a map, indicator series as a chart. Each is a separate page to write and check, and each adds to the tool list. No client evaluation exists (epic #83), so there is no evidence yet on which of them a person would use | no |
| D. A page that calls tools | The page could fetch the next rows itself. A page that calls tools makes portal requests the model did not ask for, each charged to the rate limits, and the calls would need their own authorisation and visibility rules. Nothing measured says paging through the assistant is a problem | no |

Why: option B is the smallest form of the owner's request: the one tool whose result is a table gets a table. C and D wait for evidence that people need them.

## Decision

1. **One tool, one page.** `read_tabular_resource` names the page `ui://tn-gov-data/table-preview.html` in `_meta.ui.resourceUri`, and in the older flat key `ui/resourceUri` with the same value. No other tool names a page.
2. **Capability.** Five programs list the tool: `tn-opendata-mcp`, `tn-agridata-mcp`, `tn-datagovtn-mcp`, `tn-openculture-mcp` and `tn-transport-mcp`. They declare `resources` with no option: no `subscribe`, no `listChanged`. `tn-ins-mcp`, `tn-environnement-mcp` and `tn-interieur-mcp` declare tools only and answer resource methods `-32601` as before.
3. **What is served.** `resources/list` returns the one page; `resources/read` returns it with the MIME type `text/html;profile=mcp-app`; `resources/templates/list` returns an empty list. Any other address is refused.
4. **Display only.** The page shows the rows, sorts the rows shown, and asks the assistant to open the file's source address when that address starts with `http://` or `https://`. It calls no tool, sends no message, changes no model context, and names no other origin.
5. **The tool result does not change.** Text and structured content are the same whether or not the client supports MCP Apps. The tool's description gains one sentence: "In an assistant that supports MCP Apps, the user is also shown these rows as a table."
6. **The security decision** ADR-0011 decision 6 asks for:

   | Point | Answer |
   |---|---|
   | Authorisation | Unchanged. Over standard input and output there is none. Over HTTP the edge checks the token before any method reaches the server, resource methods included |
   | Read-only guarantee | The page is a constant compiled into the program. Reading it reaches no portal, no file and no network |
   | Sanitisation | The resource holds no portal text. The rows the page shows come from the tool result, after the sanitiser, and the page writes every value as text, never as HTML |
   | Rate cost | No portal request. Over HTTP a read is charged to the caller's bucket like any request. The answer carries a five-minute `ttlMs` hint |
   | Client answers treated as untrusted | The server sends the client no request. The page's one request goes to the assistant, which decides whether to open the address |
   | Identifier validation | One exact address is served. There are no templates and no parameters |

7. **The SDK file.** The page includes `app-with-deps.js` of `@modelcontextprotocol/ext-apps` 2.2.0, copied unchanged into `crates/tn-ckan-server/widget/`. A unit test pins its SHA-256. `crates/tn-ckan-server/widget/THIRD-PARTY-NOTICES.txt` records where it came from and the licence texts published with it, and is shipped in the release archive and in each bundle.
8. **ADR-0011 decision 5 is amended, not replaced.** It now reads: tools, and this one page. No portal data is offered as a resource; the criterion in that decision for a data resource is unchanged. Prompts, completions, tasks, sampling, elicitation and roots stay declined.
9. **Each further page is a new decision.** A second page, a page that calls a tool, or a page that names another origin needs its own row in this record or a new record, before it is written.

Status: ACCEPTED. Every point is decided; what is not yet known is listed below.

## What stays open

| Point | State |
|---|---|
| No run in an assistant | The page was checked on 2026-12-19 in headless Chromium against the SDK's own host code (26 checks, `scripts/widget-check/check.sh`). Whether Claude or any other assistant shows it as intended has not been tried. |
| Licence notices | Whether the notices file meets the terms of the vendored code's licences is a question for qualified review. This record draws no legal conclusion. |
| Benefit | No client evaluation exists (epic #83). Whether people use the table is not measured. |

## Consequences and trade-offs

- Five programs now declare two capabilities. A client that lists resources sees one entry it cannot use as data.
- The tool list of those programs grows by the `_meta` keys and one sentence.
- A JavaScript file is part of the product. Cargo's advisory and licence checks do not read it; an update is a manual step with three parts: the file, its pinned hash, the notices.
- The browser check needs Node.js and Chromium, so it is not part of the local gate. A unit test fails when the page changes and the recorded check does not, which forces the check to be run again.

## Affected components, contracts, questions and data domains

| What | Which |
|---|---|
| Code | `crates/tn-ckan-server/src/widget.rs`, `crates/tn-ckan-server/src/server.rs`, `crates/tn-mcp-common/src/identity.rs`. |
| Contract | The tool schema golden files of those five programs, the capability register, the protocol-feature table in `docs/01-program/COMPATIBILITY.md`, the threat model. |
| Data domains | None new. The page shows what `read_tabular_resource` already returns. |

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

| Concern | Effect |
|---|---|
| Security | The six answers above. The page's own text names no other origin (`the_page_we_wrote_names_no_other_origin`), and the browser check confirms that hostile HTML in a cell is shown as text and that nothing is loaded from another origin. |
| Privacy | The page shows the person the same rows the model received and sends them nowhere. The posture of ADR-0013 is unchanged. |
| Performance | Reading the page costs no portal request. The page is built once per process. |
| Compatibility | Released in a minor version. A client that ignores `_meta` and resources observes one longer description and nothing else. |
| Tunisia-specific | Cell text sets its own direction, so Arabic and French values in one table each read correctly. Numbers are shown as the server returned them, with no reformatting. |

## Validation

- `tests/conformance/tests/table_preview.rs`: `resources_are_declared_bare_and_only_beside_the_previewed_tool`, `the_page_is_named_on_the_one_tool_it_previews`, `a_client_is_served_the_one_page_and_nothing_else`, `the_other_servers_refuse_resource_methods`.
- `crates/tn-ckan-server/src/widget.rs`: `the_sdk_file_is_the_one_the_notices_record`, `the_page_we_wrote_names_no_other_origin`, `the_page_is_the_one_the_browser_check_passed`.
- `tests/conformance/tests/protocol.rs`: `the_capability_register_matches_what_is_declared_and_called`.
- `scripts/widget-check/check.sh`, run by hand; its result and date are in [`TABLE-PREVIEW.md`](../../04-ops-reference/TABLE-PREVIEW.md).

## Review this decision when

- The first run in a real assistant shows the page behaving differently from the check.
- The MCP Apps extension changes the MIME type, the `_meta` key or the handshake.
- A new release of `@modelcontextprotocol/ext-apps` fixes a security defect.
- A client evaluation (epic #83) shows people do not use the table, or shows a second page would be used.
- Someone asks for a page that calls a tool or reaches another origin.

## Related work

- [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) decisions 5 and 6, which this record amends and applies.
- [ADR-0009](ADR-0009-handling-untrusted-portal-content.md) on untrusted portal text.
- [ADR-0013](ADR-0013-personal-data-in-relayed-portal-rows.md) on rows relayed as published.
- [`BUNDLES.md`](../../04-ops-reference/BUNDLES.md): a bundle installs one of these programs, page included.

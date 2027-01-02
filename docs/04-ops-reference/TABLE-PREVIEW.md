# Table preview

When an assistant reads a portal file with `read_tabular_resource`, an assistant that
supports MCP Apps can also show the rows as a table you can sort. The table is a page the
server supplies; the assistant shows it beside the answer and hands it the tool result. This
page says which programs serve it, what it shows, what you can do in it and how it was
checked.

Nothing changes for an assistant that does not support MCP Apps: it gets the same text and
the same JSON as before, and ignores the page.

The decision behind this page, and its limits, are in
[ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md).

![How the table preview reaches you: the assistant calls read_tabular_resource and gets the same text and JSON as always. An assistant that does not support MCP Apps answers from them and ignores the page. One that does reads the page the server supplies, shows it beside the answer and hands it the tool result. In the page you can sort the rows shown, ask the assistant to open the source file, which the assistant decides, and see more rows by asking the assistant for the offset the footer names: the page fetches nothing itself.](../assets/diagrams/table-preview.svg)

## Which programs serve it

The programs that list `read_tabular_resource` serve the page, from version 0.14.0:
`tn-opendata-mcp` and the four single-portal programs, `tn-agridata-mcp`,
`tn-datagovtn-mcp`, `tn-openculture-mcp` and `tn-transport-mcp`.

`tn-ins-mcp`, `tn-environnement-mcp`, `tn-interieur-mcp`, `tn-publications-mcp` and `tn-geo-mcp` have
no such tool and no page.

## What the table shows

| Part | What it holds |
|---|---|
| Title | The sheet's name when the result names a sheet; otherwise "Table preview" |
| Summary line | The file format, which rows are shown, how many rows were parsed, how many columns |
| Terms line | The producer, the licence as the source states it (or that the source states none), and when the source was last updated, each only when the result gives it |
| Notes | The confidence in the header row when it is not `high`, and each caveat of the result |
| Notes from the server | The warnings of the result, in a list that stays closed until opened |
| Table | One column per column of the result, with its inferred type under the name, and the row number as the file counts it |
| Footer | Whether more rows follow, and from which offset to ask for them |
| Button | "Open the source file": asks the assistant to open the file's address |

Cell values are shown as the server returned them. A number in a cell is not reformatted,
and an empty cell is marked as empty.

Each cell sets its own text direction, so Arabic and French values in one table each read
correctly.

Only row numbers and the counts in the summary line and the footer are written with
thousands separators.

## What you can do in it

| Action | How it works |
|---|---|
| Sort | Select a column heading to sort the rows shown: ascending, then descending, then the order the file gave. The sort covers the rows shown, not the whole file, and the page says so |
| Open the source file | The page asks the assistant to open the address. The assistant decides whether to do it |
| See more rows | Ask the assistant for the rows from the offset the footer names. The page does not fetch rows itself |

## What the page cannot do

The page calls no tool and sends no message for you.

It loads nothing from any website: the page and its script are compiled into the program.

It does not filter, hide or correct values. A column that holds names or contact details is
shown as the portal published it
([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)).

The server has no setting to turn it off. An assistant decides whether to show it.

## What a client observes

| Request | Answer |
|---|---|
| `initialize` | `capabilities` holds `tools` and `resources`, each with no option |
| `tools/list` | `read_tabular_resource` carries `_meta.ui.resourceUri` and `_meta["ui/resourceUri"]`, both `ui://tn-gov-data/table-preview.html` |
| `resources/list` | One resource: that address, MIME type `text/html;profile=mcp-app` |
| `resources/read` of that address | The page: 278,214 bytes of HTML in version 0.14.0 |
| `resources/read` of any other address | Refused: `-32002`, or `-32602` for a client at revision `2026-07-28` |
| `resources/templates/list` | An empty list |
| `resources/subscribe`, `resources/unsubscribe` | `-32601` |

## How the page was checked

The page was checked on 2026-12-19 in headless Chromium, driven by the host code of
`@modelcontextprotocol/ext-apps` 2.2.0: 26 checks, all passed. The page loaded was the one a
built `tn-opendata-mcp`, started with no network, answered `resources/read` with: 278,214
bytes.

The checks cover the handshake, the rows and their numbering, the summary, terms, notes and
warnings, an empty cell, text direction, HTML in a cell shown as text, sorting, the
open-link request, a dark theme, a refused read, a result that is not a table, and that
nothing is loaded from another origin.

Page checked: `sha256:2e9f4ab280c68f31d1dc812ae81cfad0d20f3316ad4ff4ed85c0b80255fe7ba6`

The unit test `the_page_is_the_one_the_browser_check_passed` in
`crates/tn-ckan-server/src/widget.rs` fails when `crates/tn-ckan-server/widget/table.html`
no longer has that hash. To change the page: edit it, run the check, and write the new hash
and date here.

```bash
scripts/widget-check/check.sh --program target/debug/tn-opendata-mcp
```

That form starts a built program and loads the page it serves, which is the page an
assistant gets. Without `--program`, the script assembles the page from the two source files
instead, which needs no build:

```bash
scripts/widget-check/check.sh
```

The check needs Node.js and a Chromium that Playwright can start. Node.js 22 was used; no
older version was tried. It is not part of `scripts/ci-local.sh`.

## What is not checked

No assistant has shown this page. The check uses the SDK's host code, not Claude or any
other assistant, so how an assistant frames, sizes or themes the page is not known.

No phone or narrow screen was tried.

No screen reader was tried. The table uses ordinary table markup and `aria-sort`; that is not
the same as a test.

## The script inside the page

The page includes `app-with-deps.js` from `@modelcontextprotocol/ext-apps` 2.2.0, unchanged.
`crates/tn-ckan-server/widget/THIRD-PARTY-NOTICES.txt` records where the file came from, its
SHA-256 and the licence texts published with it. The same notices file is in the release
archive and in each bundle as `THIRD-PARTY-NOTICES.txt`.

Whether those notices meet the licences' terms is a question for qualified review; this page
does not decide it.

Updating the script is three steps in one change: replace the file, update `SDK_SHA256` in
`crates/tn-ckan-server/src/widget.rs`, and update the notices. Then run the check.

## Related documents

- [ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md): why the page exists, and its limits.
- [ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md): why portal rows are shown as published.
- [`BUNDLES.md`](BUNDLES.md): the bundles that carry the notices file.
- [`TOOL-REFERENCE.md`](TOOL-REFERENCE.md): what `read_tabular_resource` takes and returns.

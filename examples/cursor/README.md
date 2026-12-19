# Cursor

## Where the file goes

| Scope | Path |
|---|---|
| One project | `.cursor/mcp.json` in the project root |
| Every project | `~/.cursor/mcp.json` |

Copy [`mcp.json`](mcp.json) to whichever you want, then reload Cursor.

Project scope puts the server next to the work that needs it, and committing
`.cursor/mcp.json` gives everyone on the repository the same tools. Nothing in the file is a
secret: the portals are public and need no key.

## Checking

Cursor lists MCP servers in Settings → MCP. `tn-opendata` should appear with twenty tools.
If it shows none, the path to the program is wrong or the file is not valid JSON; a trailing
comma is the usual cause.

## Environment variables

None is required. To set one, add an `env` object to the entry, as the
[Claude Desktop example](../claude-desktop/README.md#environment-variables) shows. Do **not**
set `TN_MCP_TRANSPORT=http`: Cursor starts the server over stdio.

## What is and is not known

The file locations above were written from the vendor's description of its configuration
file and were not re-read from the vendor's documentation on a recorded date, and this
configuration has not been run in the client: the
[client verification log](../../docs/07-reference/CLIENT-VERIFICATION.md#cursor) records
no run. If a path here is wrong for your version, the vendor's documentation wins; tell us
which version and what you found.

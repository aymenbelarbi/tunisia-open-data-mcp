# Cursor

To connect Cursor, copy [`mcp.json`](mcp.json) into one project or into your home folder,
then reload Cursor. This page says where the file goes, how to check that Cursor sees the
server, and how to set a variable.

![If only one project needs the server, put mcp.json in the folder .cursor of that project and commit it, so that everyone on the repository has the same tools. If every project needs it, put the file in the folder .cursor of your home. Then reload Cursor, which should list tn-opendata with twenty tools.](../../docs/assets/diagrams/cursor-place.svg)

## Where the file goes

| Scope | Path |
|---|---|
| One project | `.cursor/mcp.json` in the project root |
| Every project | `~/.cursor/mcp.json` |

Copy [`mcp.json`](mcp.json) to whichever you want, then reload Cursor.

Project scope puts the server next to the work that needs it, and committing
`.cursor/mcp.json` gives everyone on the repository the same tools. Nothing in the file is a
secret: the portals are public and need no key.

To add another server, give it its own entry inside `mcpServers`, as the
[Claude Desktop example](../claude-desktop/README.md#adding-more-servers) shows.

## How to check that Cursor sees the server

Cursor lists MCP servers in Settings → MCP. `tn-opendata` should appear with twenty tools.

If it shows none, the path to the program is wrong or the file is not valid JSON; a trailing
comma is the usual cause.

## Environment variables

None is required. To set one, add an `env` object to the entry, as the
[Claude Desktop example](../claude-desktop/README.md#environment-variables) shows.

Do not set `TN_MCP_TRANSPORT=http`: Cursor starts the server over stdio.

## What has not been checked

The file locations above were written from the vendor's description of its configuration
file. They were not re-read from the vendor's documentation on a recorded date.

This configuration has not been run in the client: the
[client verification log](../../docs/07-reference/CLIENT-VERIFICATION.md#cursor) records
no run. If a path here is wrong for your version, the vendor's documentation wins;
[open an issue](../../../../issues) that names your version and what you found.

# Cursor

## Where the file goes

| Scope | Path |
|---|---|
| One project | `.cursor/mcp.json` in the project root |
| Every project | `~/.cursor/mcp.json` |

Copy [`mcp.json`](mcp.json) to whichever you want, then reload Cursor.

Project scope is usually right: it puts the server next to the work that needs
it, and committing `.cursor/mcp.json` gives everyone on the repository the same
tools. Nothing in this config is a secret — there are no credentials to leak,
because the portals are public and keyless.

## Verifying

Cursor lists MCP servers in Settings → MCP. `tn-opendata` should appear with
seventeen tools. If it shows zero, the binary path is wrong or the file is not
valid JSON — a trailing comma is the usual cause.

## Environment

Same as Claude Desktop: nothing is required. Add an `env` object for `RUST_LOG`
or `TN_LOG_FORMAT` if you want them.

Do **not** set `TN_MCP_TRANSPORT=http`; Cursor launches the server over stdio.

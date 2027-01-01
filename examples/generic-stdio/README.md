# Any other stdio client

A client that starts MCP servers itself and talks to them over standard input and output
needs one entry: the path to the program. It needs no credential, no port and no environment
variable.

[`mcp.json`](mcp.json) is that entry in the `mcpServers` shape that most clients read
(Claude Desktop, Cursor and many others use it). Where a client wants the file is in its own
documentation; look for "MCP servers" in its settings.

![The client reads one entry that holds the path of the program. It starts the program itself and talks to it over standard input and output. The program asks the portals when a question needs it. No port, credential or variable is needed.](../../docs/assets/diagrams/stdio-entry.svg)

## A client that takes a command instead of a file

Where the client has no file and takes a command, give it the program and no arguments:

```sh
/usr/local/bin/tn-opendata-mcp
```

Claude Code is such a client: `claude mcp add --transport stdio --scope user tn-opendata -- /usr/local/bin/tn-opendata-mcp`.

## What not to set

Do not set `TN_MCP_TRANSPORT=http` here: the client starts the server over stdio.

## How to check that the client sees the server

Ask the client to list its MCP servers or tools. `tn-opendata` should appear with its tools,
and `list_portals` should answer with the state of each portal.

If the client shows nothing, run the program in a terminal. It prints a startup line to
stderr and waits on stdin, which is correct. The requests in
[`examples/cli/`](../cli/README.md) tell a server fault from a client fault.

## What has not been checked

This file was not written from a given client's documentation, and no client has been run
with it. The state of each client is in the
[client verification log](../../docs/07-reference/CLIENT-VERIFICATION.md#generic-stdio).

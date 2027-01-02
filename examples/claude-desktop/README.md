# Claude Desktop

To connect Claude Desktop, merge [`config.json`](config.json) into Claude Desktop's
configuration file and restart it. This page says where that file is on each operating
system, how to set a variable or add more servers, and what to check when the tools do not
appear.

## Where the file goes

| Platform | Path |
|---|---|
| macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
| Linux | `~/.config/Claude/claude_desktop_config.json` |

Merge [`config.json`](config.json) into that file. If the file does not exist, create it
with the content of `config.json`. If you already have `mcpServers`, add the entry inside it;
do not replace the object.

Then restart Claude Desktop. **The file is read once at startup**, so an edit without a
restart looks like a broken install.

On Windows use a full path with escaped backslashes:
`"C:\\Program Files\\tunisia-open-data-mcp\\tn-opendata-mcp.exe"`.

## Environment variables

None is required. To set one, add an `env` object to the entry:

```json
{
  "mcpServers": {
    "tn-opendata": {
      "command": "/usr/local/bin/tn-opendata-mcp",
      "env": { "RUST_LOG": "debug" }
    }
  }
}
```

The variables a desktop user is most likely to need are in the
[top-level README](../../README.md#configuration); every variable, with its default, is in
[`DEPLOYMENT.md`](../../docs/04-ops-reference/DEPLOYMENT.md#environment).

Do not set `TN_MCP_TRANSPORT=http` here. Claude Desktop starts the server and talks to it
over stdin and stdout, and remote mode would leave it with nothing to talk to.

## Adding more servers

Each server is a separate entry. The statistics, environment, interior and publications servers
cover sources the CKAN portals do not, and the geography server holds the administrative map. `tn-publications-mcp` is in every release from
version 1.5.0. `tn-geo-mcp` is newer than version 1.9.0, so leave its line out unless you built it:

```json
{
  "mcpServers": {
    "tn-opendata": { "command": "/usr/local/bin/tn-opendata-mcp" },
    "tn-ins": { "command": "/usr/local/bin/tn-ins-mcp" },
    "tn-environnement": { "command": "/usr/local/bin/tn-environnement-mcp" },
    "tn-interieur": { "command": "/usr/local/bin/tn-interieur-mcp" },
    "tn-publications": { "command": "/usr/local/bin/tn-publications-mcp" },
    "tn-geo": { "command": "/usr/local/bin/tn-geo-mcp" }
  }
}
```

## What to check when the tools do not appear

![First restart Claude Desktop, because it reads its file once at start. If the tools are still missing, run the program in a terminal. If it prints a startup line and waits, the program works, and the path or the JSON of the configuration file is wrong. If it does not start, the file is not executable or macOS has quarantined it.](../../docs/assets/diagrams/claude-desktop-check.svg)

1. Run the program in a terminal. It prints a startup line to stderr and then waits for
   JSON-RPC on stdin. That is correct.
2. Check that the path in the configuration is absolute and that the file is executable.
3. macOS Gatekeeper may quarantine a downloaded binary:
   `xattr -d com.apple.quarantine /usr/local/bin/tn-opendata-mcp`.
4. Look at Claude Desktop's own MCP log, which captures the server's stderr.

A server that starts while every portal is unreachable is working as designed:
`list_portals` says which are down and why. More symptoms are in the
[top-level README](../../README.md#when-something-goes-wrong).

## What has not been checked

The file locations above were written from the vendor's description of its configuration
file. They were not re-read from the vendor's documentation on a recorded date.

This configuration has not been run in the client: the
[client verification log](../../docs/07-reference/CLIENT-VERIFICATION.md#claude-desktop)
records no run. If a path here is wrong for your version, the vendor's documentation wins;
[open an issue](../../../../issues) that names your version and what you found.

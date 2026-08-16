# Claude Desktop

## Where the file goes

| Platform | Path |
|---|---|
| macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
| Linux | `~/.config/Claude/claude_desktop_config.json` |

Merge [`config.json`](config.json) into that file — if you already have
`mcpServers`, add the entry rather than replacing the object — then **restart
Claude Desktop**. The config is read once at startup, so an edit without a
restart looks exactly like a broken install.

On Windows use a full path with escaped backslashes:
`"C:\\Program Files\\tn-gov-data-mcp\\tn-opendata-mcp.exe"`.

## No environment variables are required

Every portal is public and keyless. These are optional:

| Variable | Default | Why you might set it |
|---|---|---|
| `RUST_LOG` | `info` | `debug` while diagnosing |
| `TN_LOG_FORMAT` | `human` here | `json` if you collect the logs |
| `TN_DRIFT_BASELINE` | platform state directory | Explicit path for portal-drift fingerprints |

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

Do **not** set `TN_MCP_TRANSPORT=http` here. Claude Desktop launches the server
and talks to it over stdin and stdout; remote mode would leave it with nothing
to talk to.

## Adding more servers

Each is a separate entry. The statistics, environment and interior servers cover
sources the CKAN portals do not:

```json
{
  "mcpServers": {
    "tn-opendata": { "command": "/usr/local/bin/tn-opendata-mcp" },
    "tn-ins": { "command": "/usr/local/bin/tn-ins-mcp" },
    "tn-environnement": { "command": "/usr/local/bin/tn-environnement-mcp" },
    "tn-interieur": { "command": "/usr/local/bin/tn-interieur-mcp" }
  }
}
```

## If it does not appear

1. Run the binary in a terminal. It should print a startup line to **stderr**
   and then wait — that is correct. It is waiting for JSON-RPC on stdin.
2. Check the path in the config is absolute and executable.
3. macOS Gatekeeper may quarantine a downloaded binary:
   `xattr -d com.apple.quarantine /usr/local/bin/tn-opendata-mcp`.
4. Look at Claude Desktop's own MCP log; the server's stderr is captured there.

A server that starts with every portal unreachable is **working as designed** —
`list_portals` will tell you which are down and why. See
[`../../docs/06-runbooks/troubleshooting.md`](../../docs/06-runbooks/troubleshooting.md).

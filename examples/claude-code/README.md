# Claude Code

You connect Claude Code to the server with one command. Run it, then check that Claude Code
lists the server. This page gives the line, the scopes it can be added in, and how to check
and remove it.

## Add the server

Install the program first ([`examples/README.md`](../README.md#connect-a-server-in-three-steps)),
then run:

```sh
claude mcp add --transport stdio --scope user tn-opendata -- /usr/local/bin/tn-opendata-mcp
```

Everything after `--` is the program and its arguments, and the program takes none. On
Windows give the full path to the `.exe`. The server needs no credential, port or environment
variable.

## Choose a scope

| Scope | Flag | Where Claude Code keeps the entry | Who sees it |
|---|---|---|---|
| Every project of yours | `--scope user` | your user configuration | you |
| One project, private | `--scope local` (Claude Code's default) | your configuration, keyed to the project | you, in that project |
| One project, shared | `--scope project` | `.mcp.json` in the project root | everyone who uses the repository |

The scope names and the `.mcp.json` file are from Claude Code's MCP documentation
([code.claude.com/docs/en/mcp](https://code.claude.com/docs/en/mcp)); the entries are not
described further here because the documentation owns them. Nothing in the entry is a secret,
so a shared `.mcp.json` is safe to commit.

## Check that Claude Code sees the server

```sh
claude mcp list
```

`tn-opendata` should be listed. Inside a session, `/mcp` shows each server and its state. Ask
Claude Code to call `list_portals`; it should answer with the state of each portal. If it shows
no server, or an error, run `/usr/local/bin/tn-opendata-mcp` in a terminal: it prints a startup
line to stderr and waits on stdin, which is correct. The requests in
[`examples/cli/`](../cli/README.md) tell a server fault from a client fault.

## Remove it

```sh
claude mcp remove tn-opendata
```

## What has not been checked

No run of Claude Code against this server is recorded. The command and the scope names were
written from the vendor's documentation and were not run on a real client, so if a flag has
changed in your version, the vendor's documentation wins. The log is the
[client verification log](../../docs/07-reference/CLIENT-VERIFICATION.md#claude-code); a dated
run goes there, signed by the person who ran it.

# Examples

This folder holds the files the installation steps use: a configuration file for each
assistant, requests to send to a server by hand, and prompts to start from. How to install a
server, connect it and check that it works is in the
[top-level README](../README.md#1-install).

| Path | What it holds |
|---|---|
| [`claude-desktop/`](claude-desktop/) | `config.json` for Claude Desktop, and where the file goes on each operating system |
| [`claude-code/`](claude-code/) | The `claude mcp add` command, its scopes, and how to check and remove the server |
| [`cursor/`](cursor/) | `mcp.json` for Cursor |
| [`generic-stdio/`](generic-stdio/) | `mcp.json` for any other client that starts a server over stdio, and the one-line form |
| [`cli/`](cli/) | Requests to send to a server from a terminal, to tell a server fault from a client fault |
| [`hosted/`](hosted/) | An environment for a server behind an HTTPS proxy, two commands that prove it works, and what a hosted connector must be given |
| [`deploy/`](deploy/) | Everything the [hosting guides](../docs/04-ops-reference/hosting/README.md) start: Docker Compose, Kubernetes, AWS Lambda, Google Cloud Run, Modal, Render and a tunnel |
| [`relay/`](relay/) | For a machine in Tunisia that lets programs abroad read the sites closed to them: a service unit, its settings and a proxy file. The steps are in [`relay.md`](../docs/06-runbooks/relay.md) |
| [`prompts/`](prompts/) | Prompts that follow the usual path: search, read the description, read the file |

## Connect a server in three steps

![Get the program, put its path into the client's configuration, restart the client, and ask a question. The client starts the program itself. No key, account, port or variable is needed.](../docs/assets/diagrams/connect-three-steps.svg)

1. Get the program. From a clone of the repository:

   ```sh
   cargo build --release --bin tn-opendata-mcp
   sudo install -m 755 target/release/tn-opendata-mcp /usr/local/bin/
   ```

   Inside an unpacked release archive the program is already built. From the archive's top
   folder:

   ```sh
   sudo install -m 755 tn-opendata-mcp /usr/local/bin/
   ```

2. Point a client at it.

   - Claude Desktop: merge [`claude-desktop/config.json`](claude-desktop/config.json) into
     its configuration file ([where that file is](claude-desktop/README.md)).
   - Cursor: copy [`cursor/mcp.json`](cursor/mcp.json) ([where to](cursor/README.md)).
   - Any other stdio client: [`generic-stdio/mcp.json`](generic-stdio/mcp.json) ([how](generic-stdio/README.md)).
   - A hosted connector: [`hosted/`](hosted/README.md).
   - Claude Code: no file ([details](claude-code/README.md)). Run this once, then check it with
     `claude mcp list`, or `/mcp` in a session:

     ```sh
     claude mcp add --transport stdio --scope user tn-opendata -- /usr/local/bin/tn-opendata-mcp
     ```

3. Restart the client and ask it something from
   [`prompts/flagship-path.md`](prompts/flagship-path.md).

You need no environment variable, key or account.

## Where to go next

The top-level README says [which program to install](../README.md#which-program-to-install),
[how to read an answer](../README.md#how-to-read-an-answer) and
[what to do when something goes wrong](../README.md#when-something-goes-wrong).

The [client verification log](../docs/07-reference/CLIENT-VERIFICATION.md) records which
client products these files were seen to work with: one run is recorded, Claude Code on
2026-12-21, and no other client product has been run.

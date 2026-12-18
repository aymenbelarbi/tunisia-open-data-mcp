# Examples

Client configuration files, requests to send by hand, and prompts. How to install a server,
connect it and check it is in the [top-level README](../README.md#1-install); this folder
holds the files those steps use.

| Path | What it holds |
|---|---|
| [`claude-desktop/`](claude-desktop/) | `config.json` for Claude Desktop, and where the file goes on each operating system |
| [`cursor/`](cursor/) | `mcp.json` for Cursor |
| [`cli/`](cli/) | Requests to send to a server from a terminal, to tell a server fault from a client fault |
| [`hosted/`](hosted/) | An environment for a server behind an HTTPS proxy, and two commands that prove it works |
| [`prompts/`](prompts/) | Prompts that follow the usual path: search, read the description, read the file |

## Quick start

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
   - Claude Code: no file. Run this once, then check it with `claude mcp list`, or `/mcp`
     in a session:

     ```sh
     claude mcp add --transport stdio --scope user tn-opendata -- /usr/local/bin/tn-opendata-mcp
     ```

3. Restart the client and ask it something from
   [`prompts/flagship-path.md`](prompts/flagship-path.md).

No environment variable, key or account is needed.

The top-level README says [which program to install](../README.md#which-program-to-install),
[how to read an answer](../README.md#how-to-read-an-answer) and
[what to do when something goes wrong](../README.md#when-something-goes-wrong).

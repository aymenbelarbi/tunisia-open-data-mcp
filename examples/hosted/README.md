# Hosted

This folder runs one server on a host you control, behind a proxy, for a client that runs
somewhere else. It is the only configuration in `examples/` that opens a port. This page
covers what you need, the commands that start the server and prove it works, the failure to
check first, and what to give the client.

To have a container, a proxy and a certificate set up with it, follow a
[hosting guide](../../docs/04-ops-reference/hosting/README.md) instead.

The other examples ship a configuration file to paste into a client. This one ships
[`env.example`](env.example) instead, because a hosted connector is configured in the
client's own interface: you give it a URL and a token, and everything that can go wrong is
on the server's side.

![A hosted client sends its request over HTTPS with the operator's token. A proxy ends TLS and passes the Host header on. The server checks the token and that the host is on its list, and then asks the portals. A wrong token gets 401. A host that is not on the list is refused, which is the failure to check first.](../../docs/assets/diagrams/hosted-path.svg)

## What you need

- A hostname with TLS, terminated by a proxy in front of this server. The server does not
  terminate TLS itself, by design; see
  [`DEPLOYMENT.md` § Behind a proxy](../../docs/04-ops-reference/DEPLOYMENT.md#behind-a-proxy).
- A place to run the binary that the proxy can reach.

## Start the server and prove it works

```sh
cp env.example .env
# edit the lines marked EDIT ME, and write a token (openssl rand -hex 32) after TN_MCP_TOKEN=
tn-opendata-mcp   # with .env loaded
```

**The file ships without a token value.** A copy that is not edited refuses to start with
the no-token error, so the server never runs on a credential written in the repository.

The server also refuses any token containing a known placeholder text such as `replace-me`
or `change-me`, with an error that does not print the token.

Then point the proxy at `TN_MCP_BIND` and give the client `https://<your-host>/mcp` and the
token. Have the proxy pass the client's `Host` header through: nginx needs
`proxy_set_header Host $host;` and Apache needs `ProxyPreserveHost On`.

Check the deployment before you hand it over. Both of these commands should work from
wherever the proxy runs:

```sh
curl https://tn-mcp.example.org/readyz
curl -s https://tn-mcp.example.org/mcp \
  -H "Authorization: Bearer $TN_MCP_TOKEN" \
  -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -H 'MCP-Protocol-Version: 2026-07-28' \
  -H 'Mcp-Method: server/discover' \
  -d '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{
        "io.modelcontextprotocol/protocolVersion":"2026-07-28",
        "io.modelcontextprotocol/clientCapabilities":{}}}}'
```

The first answers without a credential, with the server's status. Add the same
`Authorization` header and it also tells you the version, the uptime and which portals
answered.

The second is what a `2026-07-28` client asks first. If it returns `supportedVersions`, a
client will connect. A client on `2025-11-25` or earlier sends `initialize` instead;
[`examples/cli`](../cli/README.md#the-initialize-handshake) shows that form, and
`tests/conformance/tests/remote_lifecycle.rs` tests both over HTTP.

## Run it under systemd

[`tn-opendata-mcp.service`](tn-opendata-mcp.service) is a unit for a Linux host without a
container. It reads the edited copy of `env.example` from `/etc/tn-opendata-mcp/env`, runs as a
dynamic user with the usual systemd sandboxing, and waits 40 seconds on stop, longer than the
20-second drain. `systemd-analyze verify` on systemd 255 reported nothing for it on
2026-12-20, with a placeholder program at `/usr/local/bin/tn-opendata-mcp`. To run several
programs on one machine, [`tn-mcp@.service`](tn-mcp@.service) is the same as a template: one settings file for each
([where that is useful](../../docs/04-ops-reference/DEPLOYMENT.md#serve-the-programs-from-a-machine-in-tunisia)). The unit has not
been started with the real program, and the sandbox options have not been tested against a
long run.

## The failure to check first

`DEPLOYMENT.md`'s
[Connecting a hosted client](../../docs/04-ops-reference/DEPLOYMENT.md#connecting-a-hosted-client)
has the full table of failures. Know this one before you start:

> **`TN_MCP_ALLOWED_HOSTS` defaults to loopback.** A request arriving with
> `Host: tn-mcp.example.org` is refused by rmcp's DNS-rebinding protection, and the refusal
> does not mention the hostname, so the server looks down. Check this first; it is the last
> thing anyone thinks of.

## Which binary to run

Run `tn-opendata-mcp`. It serves all five CKAN portals from one process and can often answer
from the national catalog's copy when one portal is down. The other programs are in the
[top-level README](../../README.md#which-program-to-install).

Run one binary per process and give each process its own cache volume; never share a
directory. The cache design has a single-owner rule, and two processes sharing a volume
break it.

## What this does not cover

OAuth: this example uses a static token. A client that requires OAuth needs the server in
[OAuth mode](../../docs/04-ops-reference/DEPLOYMENT.md#oauth-mode). `env.example` shows its
settings, `TN_MCP_TLS_AT_PROXY=1` among them: the address in that file is not loopback, so the
server asks you to state that a proxy ends TLS in front of it.
[`COMPATIBILITY.md` § Clients](../../docs/01-program/COMPATIBILITY.md#clients) says what
each client family needs and what it gets.

Several tenants in one process: not supported, because the cache is single-owner.

HTTP+SSE: the deprecated transport, excluded on purpose. A client that speaks only SSE
cannot connect to this server and will not be able to.

## What to give the client

A hosted connector is set up in the client's own interface, and menus differ by product and
version, so this folder names no menu path. The connector needs three things from this
server:

- the URL `https://<your-host>/mcp`;
- Streamable HTTP as the transport, not HTTP+SSE;
- one static credential sent as `Authorization: Bearer <token>`, with the token the operator
  issued for that client application.

A client that offers only an OAuth sign-in cannot connect to a server set up this way.

Which hosted clients let you set a static header at all was read from vendors' pages on
2026-12-19 and 2026-12-20 (Claude and Mistral: yes; ChatGPT, Copilot Studio and Perplexity:
unclear; Gemini Enterprise: not established) and not read for the rest; see
[`HOSTED-CLIENT-CREDENTIALS.md`](../../docs/07-reference/HOSTED-CLIENT-CREDENTIALS.md).

No hosted client has been run against this server; the
[client verification log](../../docs/07-reference/CLIENT-VERIFICATION.md#hosted) says so.

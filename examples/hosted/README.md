# Hosted

One server on a host you control, behind a proxy, reachable by a client that
runs somewhere else. This is the only configuration in `examples/` that opens a
port.

The other examples ship a config file to paste into a client. This one ships
[`env.example`](env.example) instead, because a hosted connector is configured
in the client's own interface — you give it a URL and a token, and everything
that can go wrong is on this side.

## What you need

- A hostname with TLS, terminated by a proxy in front of this server. It does
  not terminate TLS itself, deliberately — see
  [`DEPLOYMENT.md` § Behind a proxy](../../docs/04-ops-reference/DEPLOYMENT.md#behind-a-proxy).
- A place to run the binary that the proxy can reach.
- Five minutes, most of which is DNS.

## Doing it

```sh
cp env.example .env
# edit the three lines marked EDIT ME
tn-opendata-mcp   # with .env loaded
```

Then point the proxy at `TN_MCP_BIND` and give the client
`https://<your-host>/mcp` and the token.

**Check it before you hand it over.** Both of these should work from wherever
the proxy runs:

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

The first answers without a credential with the server's status; add the same
`Authorization` header and it also tells you the version, the uptime and which
portals answered. The second
is what a `2026-07-28` client asks first — if it returns `supportedVersions`, a
client will connect. A client on `2025-11-25` or earlier sends `initialize` instead;
[`examples/cli`](../cli/README.md#the-initialize-handshake) shows that form, and both
are tested over HTTP by `tests/conformance/tests/remote_lifecycle.rs`.

## When it does not work

`DEPLOYMENT.md`'s
[Connecting a hosted client](../../docs/04-ops-reference/DEPLOYMENT.md#connecting-a-hosted-client)
has the full table. The one worth knowing before you start:

> **`TN_MCP_ALLOWED_HOSTS` defaults to loopback.** A request arriving with
> `Host: tn-mcp.example.org` is refused by rmcp's DNS-rebinding protection, and
> the refusal does not mention the hostname. It looks like the server is down.
> It is the first thing to check and the last thing anyone thinks of.

## Which binary

`tn-opendata-mcp`, for the same reason as everywhere else: it serves all four
CKAN portals from one process and can answer from a sibling when one portal is
down. See the [top-level table](../README.md#which-binary) for the rest.

Run one binary per process and one cache volume per process — never a shared
directory. The cache design has a single-owner rule, and two processes sharing
a volume break it.

## What this does not cover

**OAuth.** There is none, so a client that requires it cannot connect. See
[`COMPATIBILITY.md` § Clients](../../docs/01-program/COMPATIBILITY.md#clients)
for what each client family needs and what it gets.

**Several tenants in one process.** Not supported; the cache is single-owner.

**HTTP+SSE.** The deprecated transport, excluded on purpose. A client that
speaks only SSE cannot connect to this and will not be able to.

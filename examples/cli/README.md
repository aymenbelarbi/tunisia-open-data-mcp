# Talking to a server by hand

When a client shows nothing, these requests tell you whether the fault is in the server or
in the client. Each one is a line of JSON you pipe into the program from a shell; you need
nothing else installed. Each section says what comes back when the server works.

![Send one line of JSON to the program from a terminal. If nothing valid comes back, the fault is in the server or its path. If twenty tools come back, ask for the state of the portals. If a portal is unavailable, its reason is in the answer. If all is well, the fault is in the client's configuration.](../../docs/assets/diagrams/server-or-client.svg)

## Two ways a client starts

Every server speaks every MCP revision from `2024-11-05` to `2026-07-28`. The two families
start differently.

A `2026-07-28` client sends no handshake. Each request carries the revision and the
client's capabilities in its `_meta`, and a client may ask `server/discover` first to learn
what the server supports. The examples below use this form.

A `2025-11-25` or earlier client sends `initialize`, then `notifications/initialized`, then
its requests. Most deployed clients still do this; [the last section](#the-initialize-handshake)
shows it.

An `initialize` that names `2026-07-28` is answered at `2025-11-25`, the newest revision
that has the handshake, so pair `initialize` with `2025-11-25`.

## Does it start and list its tools?

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' \
  | tn-opendata-mcp 2>/dev/null
```

One JSON object comes back: twenty tools, each with a title and marked read-only, and
`"ttlMs":300000,"cacheScope":"public"`, which tells a client it may keep the list for five
minutes.

Diagnostics go to stderr, so `2>/dev/null` leaves clean JSON, and a stray `println!` in
server code would corrupt the protocol.

A request without the two `_meta` keys, and without an `initialize` before it, is refused
with `-32602` naming the keys that are missing.

A program whose input has ended has ten seconds to finish its answers. For a call that takes
longer, such as reading a large file, put `TN_MCP_STDIO_EOF_GRACE_SECS=300` before the
program's name.

## What does it support?

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' \
  | tn-opendata-mcp 2>/dev/null
```

It prints the revisions it speaks, its capabilities (tools, nothing else) and the
instructions a model is given before its first call.

## Which portals are up?

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_portals","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' \
  | tn-opendata-mcp 2>/dev/null
```

This answers even when every portal is down: that is the degradation contract.
`reachability` on each entry says where the portal stands, and for an `unavailable` one,
`unavailable_reason` is the diagnosis.

It takes up to three seconds. The server checks the portals in the background once it is
running, and `list_portals` gives those first checks three seconds before it answers; a
healthy portal answers in under two.

A portal still `connecting` after that has not answered its check. It is slow, or failing
and retrying (a timeout, a refused connection, an error page), and it has no
`unavailable_reason` yet, because its check has not given up. The reasons are logged to
stderr when it does, usually within a minute. To see them, keep stdin open for a minute and
read the log instead:

```sh
{ echo '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}'; sleep 60; } \
  | tn-opendata-mcp 2>&1 >/dev/null | grep 'portal'
```

## The `initialize` handshake

This is what a client on `2025-11-25` or earlier sends. The same tools come back, without
the cache hints, which that revision does not define.

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"cli","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | tn-opendata-mcp 2>/dev/null
```

Two JSON objects come back: the initialize result, then the tools.

## Remote mode

These commands start a server in remote mode, then ask it whether it is ready and what it
supports:

```sh
export TN_MCP_TRANSPORT=http TN_MCP_TOKEN="$(openssl rand -hex 32)"
tn-opendata-mcp &

curl -s localhost:8080/readyz | jq
curl -s localhost:8080/mcp \
  -H "Authorization: Bearer $TN_MCP_TOKEN" \
  -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -H 'MCP-Protocol-Version: 2026-07-28' \
  -H 'Mcp-Method: server/discover' \
  -d '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}'
```

Over HTTP a `2026-07-28` request also names itself in headers: `MCP-Protocol-Version`,
`Mcp-Method`, and for `tools/call`, `Mcp-Name` with the tool's name. A request missing
one is refused with `400` and a message naming it. A `2025-11-25` client sends
`initialize` as above, with no extra headers on that first request, and sends the
`Mcp-Session-Id` header of the answer on every later one.

Without the `Authorization` header the same request returns `401`. No setting drops the
token.

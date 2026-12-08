# Talking to a server by hand

Useful when a client shows nothing and you need to know whether the fault is the
server or the client. No dependencies beyond a shell.

## Does it start and list its tools

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"cli","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | tn-opendata-mcp 2>/dev/null
```

Two JSON objects come back: the initialize result, then twenty tools. Diagnostics
go to stderr, which is why `2>/dev/null` leaves clean JSON — and why a stray
`println!` in server code would corrupt the protocol.

## Which portals are up

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"cli","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_portals","arguments":{}}}' \
  | tn-opendata-mcp 2>/dev/null | tail -1
```

This answers even when every portal is down — that is the degradation contract.
`reachability` on each entry says where it stands, and for an `unavailable` one,
`unavailable_reason` is the actual diagnosis.

It takes up to three seconds. The server checks the portals in the background once it
is running, and `list_portals` gives those first checks three seconds before it answers:
a healthy portal answers in under two. A portal still `connecting` after that has not
answered its check: it is slow, or failing and retrying — a timeout, a refused
connection, an error page — and it has no `unavailable_reason` yet, because its check has
not given up. Those reasons are logged to stderr when it does, usually within a minute.
To see them, keep stdin open for a minute and read the log instead:

```sh
{ printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"cli","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}'; sleep 60; } \
  | tn-opendata-mcp 2>&1 >/dev/null | grep 'portal'
```

## Remote mode

```sh
export TN_MCP_TRANSPORT=http TN_MCP_TOKEN="$(openssl rand -hex 32)"
tn-opendata-mcp &

curl -s localhost:8080/readyz | jq
curl -s localhost:8080/mcp \
  -H "Authorization: Bearer $TN_MCP_TOKEN" \
  -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"curl","version":"0"}}}'
```

Without the `Authorization` header the same request returns `401`. There is no
way to turn that off — see
[`../../docs/04-ops-reference/DEPLOYMENT.md`](../../docs/04-ops-reference/DEPLOYMENT.md).

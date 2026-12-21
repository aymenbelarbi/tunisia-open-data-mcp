#!/usr/bin/env python3
"""Reference MCP server for the bench-compare harness.

Built with the official Python SDK (`mcp` 2.x), using its low-level `Server`
API.  It serves EXACTLY the tool definitions that one of our programs
returned from `tools/list`.  The driver (bench.py) captures that result into a
JSON file and this server loads it, so both sides send the same definitions.

  * `tools/list`                 -> the captured tool definitions, unchanged
  * `tools/call` `list_portals`  -> the captured result object, unchanged
  * `tools/call` anything else   -> a short error result

Transports
  * stdio                                  (--transport stdio, the default)
  * streamable HTTP, stateless, JSON mode  (--transport http)

What was configured for speed, the way a careful author would
  * Every response object is built and validated ONCE at start-up from the
    captured JSON; a handler only returns an existing object.  Nothing is
    rebuilt per call.
  * The handlers do no logging, no input-schema validation and no per-call
    allocation beyond what the SDK itself does.
  * HTTP: `stateless_http=True` (no session table, no session id) and
    `json_response=True` (one JSON body, no SSE stream per POST).
  * uvicorn: one worker, access log off, log level warning, no websocket
    stack (`ws="none"`), no `Server`/`Date` header work, keep-alive timeout
    long enough that a benchmark connection is never closed on idle.
  * The Python logging level is WARNING, so SDK debug/info lines are not built.
  * `gc.freeze()` after start-up moves the loaded modules out of the
    collector's working set.
  * Not available here, so not used: uvloop and httptools (only the standard
    asyncio loop and h11 are installed).

What was deliberately left at the SDK default: the DNS-rebinding Host/Origin
check (loopback allowlist), the request-body size cap, and the SDK's own
JSON-RPC validation.  The reference checks NO bearer token; our programs check
one on every HTTP request.
"""

import argparse
import gc
import json
import logging
import os
import sys

import anyio
import mcp_types as types
from mcp.server import Server
from mcp.server.caching import CacheHint
from mcp.server.stdio import stdio_server


def load_capture(path):
    """Read the capture file written by `bench.py capture`."""
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


def build_server(capture, keep_otel=False):
    """Build the low-level Server from a capture; all result objects are prebuilt."""
    tools_result = types.ListToolsResult.model_validate(capture["tools_list_result"])
    portals_result = types.CallToolResult.model_validate(capture["list_portals_result"])
    unknown_result = types.CallToolResult(
        content=[types.TextContent(type="text", text="unknown tool")], is_error=True
    )
    init = capture.get("initialize_result") or {}
    instructions = init.get("instructions")

    async def on_list_tools(ctx, params):
        return tools_result

    async def on_call_tool(ctx, params):
        if params.name == "list_portals":
            return portals_result
        return unknown_result

    # The protocol revision 2026-07-28 puts freshness hints on a tools/list answer; the program
    # sends ttlMs=300000 and cacheScope=public.  Declared here so that both answer alike on that wire.
    # The earlier revisions carry no such field and the SDK leaves it out of those answers.
    server = Server(
        "reference-python-sdk",
        version="1.0.0",
        instructions=instructions,
        cache_hints={"tools/list": CacheHint(ttl_ms=300000, scope="public")},
        on_list_tools=on_list_tools,
        on_call_tool=on_call_tool,
    )
    if not keep_otel:
        # The SDK adds an OpenTelemetry middleware to every Server ("drop it from this list to opt out").
        # With no exporter installed it only costs time, and a careful author who measures drops it.
        server.middleware.clear()
    return server


async def run_stdio(server):
    async with stdio_server() as (read_stream, write_stream):
        await server.run(read_stream, write_stream, server.create_initialization_options())


def run_http(server, host, port, workers=1):
    """One uvicorn process by default.  With `workers` > 1 the listening socket is shared by that
    many forked processes (what `uvicorn --workers` does), for the diagnostic of how far a
    Python deployment scales with processes; the measured runs use one."""
    import signal
    import uvicorn

    app = server.streamable_http_app(json_response=True, stateless_http=True, host=host)
    config = uvicorn.Config(
        app,
        host=host,
        port=port,
        log_level="warning",
        access_log=False,
        ws="none",
        server_header=False,
        date_header=False,
        timeout_keep_alive=600,
    )
    if workers <= 1:
        uvicorn.Server(config).run()
        return
    sock = config.bind_socket()
    children = []
    for _ in range(workers - 1):
        pid = os.fork()
        if pid == 0:
            uvicorn.Server(config).run(sockets=[sock])
            os._exit(0)
        children.append(pid)
    try:
        uvicorn.Server(config).run(sockets=[sock])
    finally:
        for pid in children:
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                pass


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--capture", required=True, help="JSON file written by `bench.py capture`")
    ap.add_argument("--transport", choices=["stdio", "http"], default="stdio")
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=8081)
    ap.add_argument("--workers", type=int, default=1, help="HTTP only: uvicorn processes sharing the socket (diagnostic; the measured runs use 1)")
    ap.add_argument("--keep-otel", action="store_true", help="leave the SDK's default OpenTelemetry middleware in place")
    args = ap.parse_args()

    logging.basicConfig(level=logging.WARNING, stream=sys.stderr)
    server = build_server(load_capture(args.capture), keep_otel=args.keep_otel)
    gc.collect()
    gc.freeze()
    if args.transport == "stdio":
        anyio.run(run_stdio, server)
    else:
        run_http(server, args.host, args.port, args.workers)


if __name__ == "__main__":
    main()

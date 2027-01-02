#!/usr/bin/env python3
"""Interoperability run of the official Python MCP SDK client (`mcp` 2.x) against the
tn-*-mcp programs, over stdio and over Streamable HTTP, with no outside network.

What it does, per program, per transport, per connect mode:
  * connects and completes the handshake; records the revision the client asked for and the
    one it got (read from the JSON-RPC messages on the wire, not from SDK constants),
    serverInfo, capabilities and the length of `instructions`;
  * tools/list as typed by the SDK, every inputSchema/outputSchema through
    jsonschema.Draft202012Validator.check_schema, ping;
  * `list_portals` (where the program has it): success, structuredContent validated against
    its outputSchema, a text block present too;
  * one tool that needs a source, with valid minimal arguments: offline it cannot reach it, so
    what comes back is recorded exactly and whether the SDK parsed it. That is `search`,
    except in the two programs whose search reads the lists they ship (`PORTAL_TOOLS`);
    there `search` is called as well and has to answer;
  * a tool name that does not exist, and a real tool given an argument it does not take;
  * where `resources` is declared: resources/list, resources/read of the listed page
    (mimeType, byte length) and resources/read of an address that is not listed.

Connect modes (the 2.x `Client(mode=...)`):
  auto    the SDK default: server/discover at the newest revision, falling back to initialize
  legacy  the initialize handshake only (the SDK asks for its newest handshake revision)

Isolation. EVERY start of a program happens inside `unshare -rn` (a network namespace with no
interface but `lo`). stdio: the client spawns `unshare -rn <program>`. HTTP: this script must
itself be started inside `unshare -rn` (run.sh does that); it brings `lo` up, starts the server
and connects to it on 127.0.0.1. It refuses to run HTTP mode outside an isolated namespace.

Output: <out>/python-<transport>.json, a list of records
  {program, client, transport, mode, check, status (pass|fail|skipped), detail, data, ms}.
Exit status 1 when any check failed.

Usage: python_client.py --transport stdio|http [--programs DIR] [--out DIR] [--only NAME,...]
                        [--modes auto,legacy] [--jobs N] [--rps N --burst N]
"""

from __future__ import annotations

import argparse
import base64
import contextvars
import http.client
import importlib.metadata
import json
import logging
import os
import re
import secrets
import signal
import socket
import subprocess
import sys
import tempfile
import time
import traceback
import warnings
from pathlib import Path

import anyio
import jsonschema
import mcp
import mcp.types as mtypes
from mcp import Client, MCPError, StdioServerParameters
from mcp.client.stdio import stdio_client
from mcp.client.streamable_http import streamable_http_client
from mcp.shared._httpx_utils import create_mcp_http_client

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import loopback_up  # noqa: E402  (helper beside this file)

CLIENT = "python"
PROGRAMS = [
    "tn-agridata-mcp", "tn-datagovtn-mcp", "tn-environnement-mcp", "tn-geo-mcp",
    "tn-ins-mcp", "tn-interieur-mcp", "tn-openculture-mcp", "tn-opendata-mcp",
    "tn-publications-mcp", "tn-transport-mcp",
]
# The programs directory default: <repo>/target/x86_64-unknown-linux-musl/release, or $TN_PROGRAMS_DIR.
DEFAULT_PROGRAMS = os.environ.get(
    "TN_PROGRAMS_DIR", str(HERE.parent.parent / "target" / "x86_64-unknown-linux-musl" / "release"))
DEFAULT_OUT = os.environ.get("TN_INTEROP_OUT", str(Path.cwd() / "sdk-interop-out"))

HANDSHAKE_REQUEST_METHODS = ("initialize", "server/discover")
CALL_TIMEOUT = 120.0  # seconds; a call that offline waits for a portal check can take ~10 s
LIST_PORTALS = "list_portals"
SEARCH = ("search", {"query": "test"})
# The call that needs a source, which has to fail with no network. `search` asks the portals,
# except in two programs: theirs reads the lists they ship, so another tool is called, and
# their `search` has to answer.
PORTAL_TOOLS = {
    "tn-geo-mcp": ("read_grid_values", {"layer": "elevation", "latitude": 36.8, "longitude": 10.18}),
    "tn-publications-mcp": ("list_publication_issues", {"publication": "finances/debt-service"}),
}
RESOURCE_PAGE_PREFIX = "ui://"
UNLISTED_URI = "ui://tn-gov-data/not-listed.html"
PROVOKED_RPCS = ("ping", "resources/list")  # sent on purpose to programs that do not serve them

# ---- bookkeeping shared by all tasks -------------------------------------------------------

CTX: contextvars.ContextVar[str] = contextvars.ContextVar("ctx", default="-")
WARNINGS: dict[str, list[str]] = {}
LOGS: dict[str, list[str]] = {}


def _show_warning(message, category, filename, lineno, file=None, line=None):  # noqa: ANN001
    WARNINGS.setdefault(CTX.get(), []).append(f"{category.__name__}: {message}")


class _LogCapture(logging.Handler):
    def emit(self, record: logging.LogRecord) -> None:
        if record.levelno >= logging.WARNING:
            LOGS.setdefault(CTX.get(), []).append(f"{record.name} {record.levelname}: {record.getMessage()}")


def flatten(exc: BaseException) -> list[BaseException]:
    """Leaf exceptions of an (arbitrarily nested) ExceptionGroup."""
    if isinstance(exc, BaseExceptionGroup):
        out: list[BaseException] = []
        for e in exc.exceptions:
            out.extend(flatten(e))
        return out
    return [exc]


def describe_exc(exc: BaseException) -> str:
    """Raw message of an exception: class and repr of every leaf."""
    return " | ".join(f"{type(e).__name__}: {e!r}" for e in flatten(exc))


class Results:
    def __init__(self, program: str, transport: str, mode: str) -> None:
        self.program, self.transport, self.mode = program, transport, mode
        self.records: list[dict] = []

    def add(self, check: str, status: str, detail: str, data=None, ms: float | None = None) -> None:
        assert status in ("pass", "fail", "skipped"), status
        self.records.append({
            "program": self.program, "client": CLIENT, "transport": self.transport, "mode": self.mode,
            "check": check, "status": status, "detail": detail, "data": data,
            "ms": None if ms is None else round(ms, 1),
        })

    async def run(self, check: str, fn) -> object:
        """Run `fn()` (async, returns (status, detail, data)); an exception is a fail with the raw message."""
        t0 = time.perf_counter()
        try:
            status, detail, data = await fn()
            self.add(check, status, detail, data, (time.perf_counter() - t0) * 1000)
            return data
        except BaseException as e:  # noqa: BLE001 - a check must never take the run down
            if isinstance(e, (KeyboardInterrupt, SystemExit)):
                raise
            self.add(check, "fail", describe_exc(e), {"traceback": traceback.format_exc()[-1500:]},
                     (time.perf_counter() - t0) * 1000)
            return None


# ---- wire recording ------------------------------------------------------------------------


def msg_to_dict(m) -> dict:
    if hasattr(m, "model_dump"):
        return m.model_dump(by_alias=True, mode="json", exclude_none=True)
    return dict(m)


class _Tap:
    """Stream wrapper that records every JSON-RPC message passing through it."""

    def __init__(self, inner, direction: str, log: list) -> None:
        self._inner, self._dir, self._log = inner, direction, log

    def _note(self, item) -> None:
        if isinstance(item, Exception):
            self._log.append((self._dir, {"transport_exception": repr(item)}))
        else:
            self._log.append((self._dir, msg_to_dict(item.message)))

    async def send(self, item, /):
        self._note(item)
        return await self._inner.send(item)

    async def receive(self):
        item = await self._inner.receive()
        self._note(item)
        return item

    def __aiter__(self):
        return self

    async def __anext__(self):
        item = await self._inner.__anext__()
        self._note(item)
        return item

    async def aclose(self):
        return await self._inner.aclose()

    async def __aenter__(self):
        await self._inner.__aenter__()
        return self

    async def __aexit__(self, *a):
        return await self._inner.__aexit__(*a)

    def __getattr__(self, name):  # e.g. last_context on context-aware streams
        return getattr(self._inner, name)


class RecordingTransport:
    """Wraps any SDK transport (an async context manager yielding two streams)."""

    def __init__(self, inner, log: list) -> None:
        self._inner, self._log = inner, log

    async def __aenter__(self):
        r, w = await self._inner.__aenter__()
        return _Tap(r, "in", self._log), _Tap(w, "out", self._log)

    async def __aexit__(self, *a):
        return await self._inner.__aexit__(*a)


def handshake_from_wire(log: list) -> dict:
    """Revision asked for and answered, read from the first handshake request on the wire."""
    out: dict = {"sequence": [], "asked": None, "got": None, "fell_back": False}
    pending: dict = {}
    for direction, m in log:
        if direction == "out" and m.get("method") in HANDSHAKE_REQUEST_METHODS:
            meta = (m.get("params") or {}).get("_meta") or {}
            asked = (m.get("params") or {}).get("protocolVersion") or meta.get("io.modelcontextprotocol/protocolVersion")
            pending[m["id"]] = (m["method"], asked)
            out["sequence"].append({"method": m["method"], "asked": asked})
        elif direction == "in" and m.get("id") in pending and ("result" in m or "error" in m):
            method, asked = pending.pop(m["id"])
            if "error" in m:
                got = {"error": m["error"]}
            elif method == "initialize":
                got = m["result"].get("protocolVersion")
            else:
                got = {"supportedVersions": m["result"].get("supportedVersions")}
            for s in out["sequence"]:
                if s["method"] == method and "got" not in s:
                    s["got"] = got
                    break
    seq = out["sequence"]
    if seq:
        out["asked"] = seq[0]["asked"]
        out["got"] = seq[0].get("got")
        out["fell_back"] = len(seq) > 1
    return out


# ---- isolation and program helpers ---------------------------------------------------------


def proc_isolated(pid: int) -> tuple[bool, str]:
    """Is /proc/<pid>'s network namespace only `lo` with no routes? (as seen from outside)"""
    try:
        dev = Path(f"/proc/{pid}/net/dev").read_text().splitlines()[2:]
        names = [ln.split(":", 1)[0].strip() for ln in dev]
        routes = [ln for ln in Path(f"/proc/{pid}/net/route").read_text().splitlines()[1:] if ln.strip()]
        return names == ["lo"] and not routes, f"interfaces={names} routes={len(routes)}"
    except OSError as e:
        return False, f"cannot read /proc/{pid}/net: {e}"


def program_version(path: str) -> str:
    out = subprocess.run(["unshare", "-rn", path, "--version"], capture_output=True, text=True, timeout=20)
    return out.stdout.strip()


def pid_from_log(logfile: Path) -> list[int]:
    """pids of every start of the program recorded in its log, oldest first."""
    pids: list[int] = []
    try:
        for line in logfile.read_text(errors="replace").splitlines():
            if '"message":"starting"' in line:
                pids.append(json.loads(line).get("pid"))
    except (OSError, ValueError):
        pass
    return pids


def tool_errors_of(result) -> dict:
    """Shape of a CallToolResult, for the records."""
    d = result.model_dump(by_alias=True, mode="json", exclude_none=True)
    return {
        "isError": bool(result.is_error),
        "has_structuredContent": result.structured_content is not None,
        "content_types": [c.type for c in result.content],
        "text": next((c.text for c in result.content if c.type == "text"), None),
        "_meta": d.get("_meta"),
    }


# ---- the checks ------------------------------------------------------------------------------


async def exercise(c: Client, R: Results, wire: list, program: str, expect_version: str) -> None:
    """All checks that need a connected client."""
    # -- handshake ------------------------------------------------------------------------
    hs = handshake_from_wire(wire)
    sdk_version = c.protocol_version
    era = "discover (2026-07-28 stateless)" if c.session.discover_result is not None else "initialize"

    async def revision():
        asked, got = hs["asked"], hs["got"]
        data = {**hs, "sdk_negotiated": sdk_version, "era": era}
        if hs["fell_back"]:
            return "fail", (f"client asked {asked} and fell back: {json.dumps(hs['sequence'])}; "
                            f"settled on {sdk_version} via {era}"), data
        if isinstance(got, str):
            ok = got == asked and sdk_version == asked
            return ("pass" if ok else "fail"), f"asked {asked}, got {got}, SDK negotiated {sdk_version} via {era}", data
        ok = sdk_version == asked
        return ("pass" if ok else "fail"), (f"asked {asked}, server answered {json.dumps(got)}; SDK negotiated "
                                            f"{sdk_version} via {era}"), data

    async def serverinfo():
        si = c.server_info
        if si is None:
            return "fail", "no serverInfo on this connection", None
        data = si.model_dump(by_alias=True, mode="json", exclude_none=True)
        ok = si.name == program and si.version == expect_version
        return ("pass" if ok else "fail"), f"name={si.name} version={si.version} (expected {program} {expect_version})", data

    async def capabilities():
        data = c.server_capabilities.model_dump(by_alias=True, mode="json", exclude_none=True)
        return ("pass" if "tools" in data else "fail"), f"declared: {json.dumps(data)}", data

    async def instructions():
        n = len(c.instructions or "")
        return ("pass" if n > 0 else "fail"), f"instructions length {n} characters", {"length": n}

    await R.run("handshake.revision", revision)
    await R.run("handshake.serverinfo", serverinfo)
    await R.run("handshake.capabilities", capabilities)
    await R.run("handshake.instructions", instructions)

    # -- tools/list -------------------------------------------------------------------------
    tools: list = []

    async def tools_list():
        nonlocal tools
        res = await c.list_tools()
        tools = list(res.tools)
        typed = all(isinstance(t, mtypes.Tool) for t in tools) and isinstance(res, mtypes.ListToolsResult)
        extra = {"ttlMs": getattr(res, "ttl_ms", None), "cacheScope": getattr(res, "cache_scope", None),
                 "nextCursor": res.next_cursor}
        data = {"count": len(tools), "names": [t.name for t in tools], **extra}
        ok = typed and len(tools) > 0 and res.next_cursor is None
        return ("pass" if ok else "fail"), (f"{len(tools)} tools typed as {type(res).__name__}/{type(tools[0]).__name__ if tools else '-'}; "
                                            f"nextCursor={res.next_cursor} ttlMs={extra['ttlMs']} cacheScope={extra['cacheScope']}"), data

    await R.run("tools.list", tools_list)

    def schema_check(kind: str):
        async def fn():
            if not tools:
                return "skipped", "tools/list did not return tools", None
            bad, n = [], 0
            for t in tools:
                s = t.input_schema if kind == "input" else t.output_schema
                if s is None:
                    bad.append(f"{t.name}: no {kind}Schema")
                    continue
                n += 1
                try:
                    jsonschema.Draft202012Validator.check_schema(s)
                    if s.get("type") != "object":
                        bad.append(f"{t.name}: {kind}Schema type is {s.get('type')!r}, not 'object'")
                except jsonschema.SchemaError as e:
                    bad.append(f"{t.name}: {e.message}")
            return ("pass" if not bad else "fail"), (f"{n}/{len(tools)} {kind}Schemas valid Draft 2020-12" + ("" if not bad else "; " + "; ".join(bad))), {"bad": bad}
        return fn

    await R.run("tools.input_schemas", schema_check("input"))
    await R.run("tools.output_schemas", schema_check("output"))

    # -- ping ---------------------------------------------------------------------------------
    async def ping():
        modern = c.session.discover_result is not None
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("always")
                await c.send_ping()
            if modern:
                return "fail", "ping answered on a 2026-07-28 connection; the SDK says ping was removed at that revision", None
            return "pass", "ping answered", None
        except MCPError as e:
            if modern and e.code == -32601:
                return "pass", (f"ping is removed at 2026-07-28; server answered {e.code} {e.message!r} "
                                f"(the SDK itself warns it only works under mode='legacy')"), {"code": e.code, "message": e.message}
            raise

    await R.run("ping", ping)

    names = {t.name for t in tools}
    by_name = {t.name: t for t in tools}

    # -- list_portals ---------------------------------------------------------------------------
    if LIST_PORTALS in names:
        holder: dict = {}

        async def lp_call():
            with anyio.fail_after(CALL_TIMEOUT):
                r = await c.call_tool(LIST_PORTALS, {}, read_timeout_seconds=CALL_TIMEOUT)
            holder["r"] = r
            shape = tool_errors_of(r)
            return ("pass" if not r.is_error else "fail"), f"isError={r.is_error} content_types={shape['content_types']}", {k: v for k, v in shape.items() if k != "text"}

        async def lp_structured():
            r = holder.get("r")
            if r is None:
                return "skipped", "list_portals call did not return", None
            if r.structured_content is None:
                return "fail", "no structuredContent", None
            v = jsonschema.Draft202012Validator(by_name[LIST_PORTALS].output_schema)
            errs = [f"{'/'.join(map(str, e.absolute_path)) or '<root>'}: {e.message[:200]}" for e in v.iter_errors(r.structured_content)]
            return ("pass" if not errs else "fail"), ("structuredContent valid against outputSchema" if not errs else "; ".join(errs[:5])), {"errors": errs[:20]}

        async def lp_text():
            r = holder.get("r")
            if r is None:
                return "skipped", "list_portals call did not return", None
            texts = [b for b in r.content if b.type == "text"]
            if not texts:
                return "fail", f"no text block; content types {[b.type for b in r.content]}", None
            try:
                same = json.loads(texts[0].text) == r.structured_content
            except ValueError:
                same = None
            return "pass", f"{len(texts)} text block(s), {len(texts[0].text)} chars; text parses to the same JSON as structuredContent: {same}", {"text_equals_structured": same, "chars": len(texts[0].text)}

        await R.run("list_portals.call", lp_call)
        await R.run("list_portals.structured", lp_structured)
        await R.run("list_portals.text", lp_text)
    else:
        for cid in ("list_portals.call", "list_portals.structured", "list_portals.text"):
            R.add(cid, "skipped", f"{program} has no {LIST_PORTALS} tool")

    # -- portal-bound tool, offline ---------------------------------------------------------------
    async def portal_call():
        name, args = PORTAL_TOOLS.get(program, SEARCH)
        if name not in names:
            return "skipped", f"no {name} tool", None
        try:
            with anyio.fail_after(CALL_TIMEOUT):
                r = await c.call_tool(name, args, read_timeout_seconds=CALL_TIMEOUT)
        except MCPError as e:
            return "pass", f"protocol error, parsed by the SDK as MCPError: code={e.code} message={e.message!r} data={e.error.data!r}", {"shape": "protocol_error", "code": e.code, "message": e.message}
        shape = tool_errors_of(r)
        shape["shape"] = "result"
        if r.is_error:
            return "pass", f"result with isError=true, SDK parsed it without complaint; text={shape['text']!r}", shape
        # A program that ships a recorded catalogue may answer from it (the statistics server
        # does). That passes only when the answer itself says the portal failed.
        status = (r.structured_content or {}).get("source_status") or []
        failed = [s.get("source") for s in status if isinstance(s, dict) and s.get("status") == "failed"]
        if failed:
            shape["failed_sources"] = failed
            return "pass", f"result with isError=false that declares the failure: source_status marks {failed} failed; text={str(shape['text'])[:200]!r}", shape
        return "fail", f"result with isError=false although the namespace has no network, and no source is marked failed; text={str(shape['text'])[:300]!r}", shape

    await R.run("portal_tool.offline", portal_call)

    async def own_search():
        if program not in PORTAL_TOOLS:
            return "skipped", f"{program} asks its portals when it searches", None
        r = await c.call_tool(*SEARCH, read_timeout_seconds=CALL_TIMEOUT)
        return ("fail" if r.is_error else "pass"), f"search of the shipped lists: isError={r.is_error}", tool_errors_of(r)

    await R.run("search.shipped_lists", own_search)

    # -- error shapes ----------------------------------------------------------------------------------
    async def unknown_tool():
        try:
            r = await c.call_tool("no_such_tool_xyz", {}, read_timeout_seconds=CALL_TIMEOUT)
        except MCPError as e:
            return "pass", f"protocol error code={e.code} message={e.message!r} data={e.error.data!r}", {"shape": "protocol_error", "code": e.code, "message": e.message}
        shape = tool_errors_of(r)
        shape["shape"] = "result"
        return ("pass" if r.is_error else "fail"), f"result isError={r.is_error} text={shape['text']!r}", shape

    async def unknown_arg():
        real = "search" if "search" in names else next(iter(names), None)
        if real is None:
            return "skipped", "no tools", None
        args = dict(SEARCH[1]) if real == "search" else {}
        args["bogus_argument"] = 1
        try:
            r = await c.call_tool(real, args, read_timeout_seconds=CALL_TIMEOUT)
        except MCPError as e:
            return "pass", f"{real}: protocol error code={e.code} message={e.message!r} data={e.error.data!r}", {"shape": "protocol_error", "code": e.code, "message": e.message}
        shape = tool_errors_of(r)
        shape["shape"] = "result"
        return ("pass" if r.is_error else "fail"), f"{real}: result isError={r.is_error} text={shape['text']!r}", shape

    await R.run("error.unknown_tool", unknown_tool)
    await R.run("error.unknown_argument", unknown_arg)

    # -- resources ----------------------------------------------------------------------------------------
    declared = c.server_capabilities.resources is not None
    if declared:
        page: dict = {}

        async def res_list():
            res = await c.list_resources()
            page["uris"] = [r.uri for r in res.resources]
            data = [{"uri": str(r.uri), "name": r.name, "mimeType": r.mime_type} for r in res.resources]
            return ("pass" if res.resources else "fail"), f"{len(res.resources)} listed: {json.dumps(data)}", {"resources": data, "nextCursor": res.next_cursor}

        async def res_read():
            if not page.get("uris"):
                return "skipped", "nothing listed", None
            uri = str(page["uris"][0])
            res = await c.read_resource(uri)
            sizes = []
            for ct in res.contents:
                if getattr(ct, "text", None) is not None:
                    sizes.append((ct.mime_type, len(ct.text.encode("utf-8")), "text"))
                else:
                    sizes.append((ct.mime_type, len(base64.b64decode(ct.blob)), "blob"))
            ok = bool(sizes) and all(m and n > 0 for m, n, _ in sizes)
            return ("pass" if ok else "fail"), f"{uri}: " + ", ".join(f"mimeType={m} bytes={n} ({k})" for m, n, k in sizes), {
                "uri": uri, "contents": [{"mimeType": m, "bytes": n, "kind": k} for m, n, k in sizes]}

        async def res_unlisted():
            try:
                res = await c.read_resource(UNLISTED_URI)
            except MCPError as e:
                return "pass", f"refused: code={e.code} message={e.message!r}", {"code": e.code, "message": e.message}
            return "fail", f"read of an unlisted address returned {len(res.contents)} content block(s)", None

        await R.run("resources.list", res_list)
        await R.run("resources.read_page", res_read)
        await R.run("resources.read_unlisted", res_unlisted)
    else:
        for cid in ("resources.list", "resources.read_page", "resources.read_unlisted"):
            R.add(cid, "skipped", "resources capability not declared by this program")

        async def undeclared():
            try:
                await c.list_resources()
            except MCPError as e:
                return ("pass" if e.code == -32601 else "fail"), f"resources/list on an undeclared capability: code={e.code} message={e.message!r}", {"code": e.code}
            return "fail", "resources/list answered although resources is not declared", None

        await R.run("resources.undeclared_probe", undeclared)


# ---- transports ------------------------------------------------------------------------------------


async def run_stdio(prog_path: str, program: str, mode: str, workdir: Path, expect_version: str) -> list[dict]:
    R = Results(program, "stdio", mode)
    CTX.set(f"{program}/stdio/{mode}")
    logfile = workdir / f"{program}.stdio.{mode}.stderr.log"
    home = workdir / f"home-{program}-stdio-{mode}"
    home.mkdir(parents=True, exist_ok=True)
    # `exec unshare -rn <program>`: the program's every start is in its own network namespace.
    params = StdioServerParameters(
        command="sh", args=["-c", 'exec unshare -rn "$0" 2>>"$1"', prog_path, str(logfile)],
        # Many calls must be served: the stdio call rate is set out of the way (#530).
        env={"HOME": str(home), "XDG_CACHE_HOME": str(home / "cache"),
             "TN_MCP_STDIO_CALL_RPS": "1000000", "TN_MCP_STDIO_CALL_BURST": "1000000"})
    wire: list = []
    devnull = open(os.devnull, "w")  # the program's stderr goes to logfile via the shell; this is the SDK's own
    t0 = time.perf_counter()
    try:
        transport = RecordingTransport(stdio_client(params, errlog=devnull), wire)
        async with Client(transport, mode=mode, read_timeout_seconds=CALL_TIMEOUT) as c:
            R.add("handshake.connect", "pass", f"connected in {mode} mode, negotiated {c.protocol_version}", None, (time.perf_counter() - t0) * 1000)

            async def isolation():
                # After the exercise, so the program has certainly logged its start (a stateless 2026-07-28
                # connection returns from connect before the program has written anything).
                pids = pid_from_log(logfile)
                if not pids:
                    return "fail", "program's pid not found in its log", None
                ok, d = proc_isolated(pids[-1])
                return ("pass" if ok else "fail"), f"program pid {pids[-1]}: {d}; process starts for this connection: {len(pids)}", {"pid": pids[-1], "starts": len(pids)}

            await exercise(c, R, wire, program, expect_version)
            await R.run("env.isolation", isolation)
    except BaseException as e:  # noqa: BLE001
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        if not any(r["check"] == "handshake.connect" for r in R.records):
            R.add("handshake.connect", "fail", describe_exc(e), {"traceback": traceback.format_exc()[-1500:]}, (time.perf_counter() - t0) * 1000)
            for cid in ALL_CHECKS:
                if cid != "handshake.connect" and not cid.startswith("http."):
                    R.add(cid, "skipped", "connect failed")
        else:
            R.add("session.teardown", "fail", describe_exc(e), {"traceback": traceback.format_exc()[-1500:]})
    else:
        R.add("session.teardown", "pass", "client closed without error")
    devnull.close()
    finish(R, f"{program}/stdio/{mode}")
    return R.records


def finish(R: Results, ctx: str) -> None:
    """Attach what the SDK warned about and logged during the session."""
    w, lg = WARNINGS.get(ctx, []), LOGS.get(ctx, [])
    # Informational record: what the SDK warned about; it never fails a run by itself.
    R.add("sdk.warnings", "pass",
          "none" if not (w or lg) else f"{len(w)} warning(s), {len(lg)} log line(s): " + " || ".join((w + lg)[:6]),
          {"warnings": w, "log": lg})


def http_req(port: int, method: str, path: str, headers: dict | None = None, body: bytes | None = None) -> dict:
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
    try:
        conn.request(method, path, body=body, headers=headers or {})
        r = conn.getresponse()
        data = r.read()
        return {"status": r.status, "headers": {k.lower(): v for k, v in r.getheaders()}, "body": data[:600].decode("utf-8", "replace")}
    finally:
        conn.close()


def free_port() -> int:
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


async def run_http(prog_path: str, program: str, mode: str, workdir: Path, expect_version: str, rps: int | None, burst: int | None) -> list[dict]:
    R = Results(program, "http", mode)
    CTX.set(f"{program}/http/{mode}")
    port = free_port()
    token = secrets.token_hex(32)
    home = workdir / f"home-{program}-http-{mode}"
    home.mkdir(parents=True, exist_ok=True)
    logfile = workdir / f"{program}.http.{mode}.stderr.log"
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(home), "XDG_CACHE_HOME": str(home / "cache"),
           "TN_MCP_TRANSPORT": "http", "TN_MCP_BIND": f"127.0.0.1:{port}", "TN_MCP_TOKEN": token}
    if rps is not None:
        env["TN_MCP_RPS"] = str(rps)
    if burst is not None:
        env["TN_MCP_BURST"] = str(burst)
    # This process is already inside `unshare -rn` (checked in main), so the server inherits that namespace.
    logf = open(logfile, "ab")
    srv = subprocess.Popen([prog_path], env=env, stdin=subprocess.DEVNULL, stdout=logf, stderr=logf)
    wire: list = []
    http_log: list = []
    t0 = time.perf_counter()
    try:
        deadline = time.time() + 20
        ready = None
        while time.time() < deadline:
            if srv.poll() is not None:
                break
            try:
                ready = await anyio.to_thread.run_sync(http_req, port, "GET", "/readyz")
                break
            except OSError:
                await anyio.sleep(0.1)
        if ready is None:
            R.add("handshake.connect", "fail", f"server did not become ready (exit={srv.poll()}); see {logfile.name}", None, (time.perf_counter() - t0) * 1000)
            for cid in ALL_CHECKS:
                if cid != "handshake.connect":
                    R.add(cid, "skipped", "server did not start")
            return R.records

        async def readyz():
            ok = ready["status"] == 200
            return ("pass" if ok else "fail"), f"GET /readyz without token -> {ready['status']} {ready['body'][:200]!r}", ready

        async def isolation():
            ok, d = proc_isolated(srv.pid)
            ok2 = loopback_up.is_isolated()
            return ("pass" if ok and ok2 else "fail"), f"server pid {srv.pid}: {d}; client: interfaces={loopback_up.interfaces()}", None

        async def auth_refused():
            body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": {}}).encode()
            hdr = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
            none = await anyio.to_thread.run_sync(lambda: http_req(port, "POST", "/mcp", hdr, body))
            wrong = await anyio.to_thread.run_sync(lambda: http_req(port, "POST", "/mcp", {**hdr, "Authorization": "Bearer " + "x" * 64}, body))
            ok = none["status"] == 401 and wrong["status"] == 401
            return ("pass" if ok else "fail"), f"no token -> {none['status']}, wrong token -> {wrong['status']}", {"no_token": none, "wrong_token": wrong}

        await R.run("http.readyz", readyz)
        await R.run("env.isolation", isolation)
        await R.run("http.auth_refused", auth_refused)

        async def on_request(req):
            try:
                body = json.loads(req.content) if req.content else {}
                rpc = f"{body.get('method')}" + (f" {(body.get('params') or {}).get('name') or (body.get('params') or {}).get('uri') or ''}" if body.get("method") in ("tools/call", "resources/read") else "")
            except (ValueError, AttributeError, Exception):  # noqa: BLE001 - the body is only for the log
                rpc = None
            http_log.append({"dir": "req", "rpc": rpc, "method": req.method, "path": req.url.path, "headers": {k: v for k, v in req.headers.items() if k.lower() in ("mcp-protocol-version", "mcp-method", "mcp-name", "mcp-session-id", "accept", "content-type")}})

        async def on_response(resp):
            http_log.append({"dir": "resp", "status": resp.status_code, "content_type": resp.headers.get("content-type"), "session_id": resp.headers.get("mcp-session-id"), "retry_after": resp.headers.get("retry-after")})

        client_http = create_mcp_http_client(headers={"Authorization": f"Bearer {token}"})
        client_http.event_hooks = {"request": [on_request], "response": [on_response]}
        try:
            async with client_http:
                inner = streamable_http_client(f"http://127.0.0.1:{port}/mcp", http_client=client_http)
                transport = RecordingTransport(inner, wire)
                async with Client(transport, mode=mode, read_timeout_seconds=CALL_TIMEOUT) as c:
                    R.add("handshake.connect", "pass", f"connected in {mode} mode, negotiated {c.protocol_version}", None, (time.perf_counter() - t0) * 1000)
                    await exercise(c, R, wire, program, expect_version)
        except BaseException as e:  # noqa: BLE001
            if isinstance(e, (KeyboardInterrupt, SystemExit)):
                raise
            if not any(r["check"] == "handshake.connect" for r in R.records):
                R.add("handshake.connect", "fail", describe_exc(e), {"traceback": traceback.format_exc()[-1500:], "http": http_log[-10:]}, (time.perf_counter() - t0) * 1000)
                for cid in ALL_CHECKS:
                    if cid not in ("handshake.connect",) and not any(r["check"] == cid for r in R.records):
                        R.add(cid, "skipped", "connect failed")
            else:
                R.add("session.teardown", "fail", describe_exc(e), {"traceback": traceback.format_exc()[-1500:]})
        else:
            R.add("session.teardown", "pass", "client closed without error")

        # HTTP-level summary: allowed answers are 2xx and 405 for the optional GET stream (spec: a server
        # that offers no SSE stream answers GET 405). Anything else, including 429, is a fail.
        statuses = [e["status"] for e in http_log if e["dir"] == "resp"]
        reqs = [(e["method"], e["path"]) for e in http_log if e["dir"] == "req"]
        pairs = []
        cur = None
        for e in http_log:
            if e["dir"] == "req":
                cur = e
            elif cur is not None:
                pairs.append((cur["method"], e["status"], cur.get("rpc")))
                cur = None
        # `ping` on a 2026-07-28 connection, and `resources/list` on a program that does not declare
        # resources, are requests this script sends on purpose to a method the program does not serve;
        # their 4xx is provoked, so it is listed apart (it is reported as a finding) and not counted here.
        provoked = [(m, s, rpc) for m, s, rpc in pairs if rpc in PROVOKED_RPCS and 400 <= s < 500]
        bad = [(m, s, rpc) for m, s, rpc in pairs
               if not (200 <= s < 300 or (m == "GET" and s == 405)) and (m, s, rpc) not in provoked]
        # `initialize` opens one session (revisions before 2026-07-28); without it there is none.
        sessions = sorted({e["session_id"] for e in http_log if e["dir"] == "resp" and e.get("session_id")})
        expected_sessions = 1 if any(rpc == "initialize" and s == 200 for _, s, rpc in pairs) else 0
        R.add("http.responses", "pass" if not bad else "fail",
              f"{len(statuses)} responses; (method, status) {sorted({(m, st) for m, st, _ in pairs})}; provoked (unserved methods sent on purpose): {provoked}; disallowed (method, status, rpc): {bad}",
              {"pairs": pairs, "provoked": provoked, "requests": len(reqs), "http_log_tail": http_log[-6:]})
        R.add("http.session", "pass" if len(sessions) == expected_sessions else "fail",
              f"{len(sessions)} distinct Mcp-Session-Id in the answers, expected {expected_sessions}", {"session_ids": sessions[:3]})
    finally:
        # graceful stop: SIGTERM, wait for the drain window (default 20 s) plus a margin
        t1 = time.perf_counter()
        if srv.poll() is None:
            srv.send_signal(signal.SIGTERM)
            try:
                await anyio.to_thread.run_sync(lambda: srv.wait(timeout=30))
            except subprocess.TimeoutExpired:
                srv.kill()
                srv.wait()
                R.add("http.shutdown", "fail", "no exit within 30 s of SIGTERM; killed", None)
            else:
                code = srv.returncode
                R.add("http.shutdown", "pass" if code == 0 else "fail", f"SIGTERM -> exit {code} after {(time.perf_counter() - t1) * 1000:.0f} ms", {"exit": code}, (time.perf_counter() - t1) * 1000)
        else:
            R.add("http.shutdown", "fail", f"server already exited with {srv.returncode}", None)
        logf.close()
    finish(R, f"{program}/http/{mode}")
    return R.records


ALL_CHECKS = [
    "handshake.connect", "handshake.revision", "handshake.serverinfo", "handshake.capabilities",
    "handshake.instructions", "tools.list", "tools.input_schemas", "tools.output_schemas", "ping",
    "list_portals.call", "list_portals.structured", "list_portals.text", "portal_tool.offline",
    "search.shipped_lists",
    "error.unknown_tool", "error.unknown_argument", "resources.list", "resources.read_page",
    "resources.read_unlisted", "env.isolation",
]


async def amain(a: argparse.Namespace) -> int:
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    workdir = Path(tempfile.mkdtemp(prefix=f"python-{a.transport}-", dir=out))
    names = [p for p in PROGRAMS if not a.only or p in a.only.split(",") or p.replace("tn-", "").replace("-mcp", "") in a.only.split(",")]
    modes = a.modes.split(",")
    progs = Path(a.programs)
    if a.transport == "http":
        # Refuse to start servers on the real network.
        if not loopback_up.is_isolated():
            print("python_client: --transport http must run inside `unshare -rn` (only lo, no routes). Refusing.", file=sys.stderr)
            return 2
        loopback_up.bring_up_loopback()
    warnings.simplefilter("always")
    warnings.showwarning = _show_warning
    logging.getLogger().addHandler(_LogCapture())
    logging.getLogger().setLevel(logging.WARNING)

    all_records: list[dict] = []
    sem = anyio.Semaphore(a.jobs)

    async def one(program: str, mode: str) -> None:
        path = str(progs / program)
        async with sem:
            expect = program_version(path).split()[-1] if os.path.exists(path) else "?"
            if not os.path.exists(path):
                R = Results(program, a.transport, mode)
                R.add("handshake.connect", "fail", f"program not found: {path}")
                all_records.extend(R.records)
                return
            if a.transport == "stdio":
                recs = await run_stdio(path, program, mode, workdir, expect)
            else:
                recs = await run_http(path, program, mode, workdir, expect, a.rps, a.burst)
            all_records.extend(recs)
            bad = [r["check"] for r in recs if r["status"] == "fail"]
            print(f"[python/{a.transport}/{mode}] {program}: {sum(r['status']=='pass' for r in recs)} pass, {len(bad)} fail {bad}", flush=True)

    async with anyio.create_task_group() as tg:
        for program in names:
            for mode in modes:
                tg.start_soon(one, program, mode)

    all_records.sort(key=lambda r: (r["program"], r["mode"], r["check"]))
    meta = {"client": CLIENT, "sdk": "mcp " + importlib.metadata.version("mcp"), "python": sys.version.split()[0],
            "transport": a.transport, "modes": modes, "rps": a.rps, "burst": a.burst, "generated": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
    (out / f"python-{a.transport}.json").write_text(json.dumps({"meta": meta, "records": all_records}, indent=1, default=str))
    return 1 if any(r["status"] == "fail" for r in all_records) else 0


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--transport", choices=["stdio", "http"], required=True)
    ap.add_argument("--programs", default=DEFAULT_PROGRAMS, help="directory holding the tn-*-mcp programs (default: $TN_PROGRAMS_DIR or <repo>/target/x86_64-unknown-linux-musl/release)")
    ap.add_argument("--out", default=DEFAULT_OUT, help="output directory (default: $TN_INTEROP_OUT or ./sdk-interop-out)")
    ap.add_argument("--only", default="", help="comma list of programs (full name or short name, e.g. ins)")
    ap.add_argument("--modes", default="auto,legacy", help="client connect modes to run (default auto,legacy)")
    ap.add_argument("--jobs", type=int, default=4, help="sessions run in parallel (default 4)")
    ap.add_argument("--rps", type=int, default=None, help="HTTP: set TN_MCP_RPS (default: leave the program's default)")
    ap.add_argument("--burst", type=int, default=None, help="HTTP: set TN_MCP_BURST (default: leave the program's default)")
    a = ap.parse_args()
    sys.exit(anyio.run(amain, a))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Check a deployed server from the outside, the way a client meets it.

    TN_MCP_TOKEN=... python3 scripts/check-deployment.py https://mcp.example.org
    python3 scripts/check-deployment.py https://mcp.example.org --token-file my-token.txt
    python3 scripts/check-deployment.py http://127.0.0.1:8080 --host mcp.example.org
    python3 scripts/check-deployment.py https://mcp.example.org --hold 150 --document

It needs Python 3.9 or later and nothing else. It calls only tools that read, and never prints
the token. Each line is `ok`, `FAIL` or `note`, with what was asked and what came back. The exit
status is 0 when nothing failed.

  --host NAME       the Host header to send, when the address in the URL is not the public name
  --hold SECONDS    keep a session's event stream open this long, to find a proxy that cuts
                    streams. Above 125 for a tunnel, above 60 for most proxies
  --document [PORTAL]  also read an XLS and a PDF file of a catalogue: the step that needs memory.
                    The national catalogue, data-gov-tn, unless another is named. It fails when
                    the catalogue does not answer the server, which some do only in Tunisia
  --ca FILE         trust this certificate authority, for a proxy with a private one
  --wait SECONDS    first wait this long for a server that is starting or asleep
"""

from __future__ import annotations

import argparse
import http.client
import json
import os
import re
import ssl
import sys
import time
import urllib.parse

NEW = "2026-07-28"
OLD = "2025-11-25"
META = {
    "io.modelcontextprotocol/protocolVersion": NEW,
    "io.modelcontextprotocol/clientInfo": {"name": "check-deployment", "version": "1"},
    "io.modelcontextprotocol/clientCapabilities": {},
}


class Answer:
    def __init__(self, status: int, headers: http.client.HTTPMessage, body: bytes, seconds: float):
        self.status, self.headers, self.body, self.seconds = status, headers, body, seconds

    def message(self) -> dict:
        """The JSON-RPC answer, from a JSON body or from the last event of a stream."""
        text = self.body.decode("utf-8", "replace")
        if "text/event-stream" in (self.headers.get("Content-Type") or ""):
            found = {}
            for event in text.replace("\r\n", "\n").split("\n\n"):
                data = "\n".join(
                    line[5:].lstrip() for line in event.split("\n") if line.startswith("data:")
                )
                if data.strip():
                    try:
                        message = json.loads(data)
                    except ValueError:
                        continue
                    if "result" in message or "error" in message:
                        found = message
            return found
        try:
            return json.loads(text)
        except ValueError:
            return {}


class Deployment:
    def __init__(self, url: str, token: str, host: str | None, ca: str | None):
        parts = urllib.parse.urlsplit(url if "://" in url else "https://" + url)
        if parts.scheme not in ("http", "https") or not parts.hostname:
            sys.exit("the address must look like https://mcp.example.org")
        self.parts, self.token, self.host = parts, token, host
        self.base = parts.path.rstrip("/")
        if self.base.endswith("/mcp"):
            self.base = self.base[: -len("/mcp")]
        self.tls = ssl.create_default_context(cafile=ca) if parts.scheme == "https" else None

    def connect(self, timeout: float) -> http.client.HTTPConnection:
        if self.tls:
            return http.client.HTTPSConnection(
                self.parts.hostname, self.parts.port or 443, timeout=timeout, context=self.tls
            )
        return http.client.HTTPConnection(
            self.parts.hostname, self.parts.port or 80, timeout=timeout
        )

    def start(self, method, path, body=None, headers=None, host=None, timeout=60.0):
        """Send a request and return the connection and the response, its body unread."""
        connection = self.connect(timeout)
        sent = {"User-Agent": "check-deployment/1"}
        if host or self.host:
            sent["Host"] = host or self.host
        if body is not None:
            sent["Content-Type"] = "application/json"
            sent["Accept"] = "application/json, text/event-stream"
        sent.update(headers or {})
        connection.request(
            method, self.base + path, None if body is None else json.dumps(body).encode(), sent
        )
        return connection, connection.getresponse()

    def ask(self, method, path, body=None, headers=None, host=None, timeout=60.0) -> Answer:
        began = time.monotonic()
        connection, response = self.start(method, path, body, headers, host, timeout)
        try:
            data = response.read()
        finally:
            connection.close()
        return Answer(response.status, response.headers, data, time.monotonic() - began)

    def call(self, method, params=None, token=None, host=None, timeout=240.0) -> Answer:
        """One request of the 2026-07-28 revision, which needs no session."""
        params = dict(params or {}, _meta=META)
        headers = {"MCP-Protocol-Version": NEW, "Mcp-Method": method}
        if "name" in params:
            headers["Mcp-Name"] = params["name"]
        bearer = self.token if token is None else token
        if bearer:
            headers["Authorization"] = "Bearer " + bearer
        body = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}
        return self.ask("POST", "/mcp", body, headers, host, timeout)


class Report:
    def __init__(self):
        self.failed = 0

    def check(self, good: bool, what: str, detail: str = "") -> bool:
        print(f"{'ok  ' if good else 'FAIL'}  {what}{': ' + detail if detail else ''}", flush=True)
        self.failed += not good
        return good

    def note(self, what: str) -> None:
        print(f"note  {what}", flush=True)


def wait_for(deployment: Deployment, seconds: float, report: Report) -> None:
    began = time.monotonic()
    while time.monotonic() - began < seconds:
        try:
            # A refused token is the server's own answer. A probe path may be the platform's.
            if deployment.call("server/discover", token="", timeout=30).status == 401:
                break
        except (OSError, http.client.HTTPException):
            pass
        time.sleep(2)
    report.note(f"waited {time.monotonic() - began:.0f} s for the server to answer")


def probes(deployment: Deployment, report: Report) -> None:
    for path in ("/healthz", "/readyz"):
        answer = deployment.ask("GET", path)
        body = answer.message()
        if answer.status == 200 and body.get("status") == "ok":
            report.check(True, f"GET {path} without a token", f"200 in {answer.seconds:.2f} s")
            extra = sorted(set(body) - {"status"})
            if path == "/readyz":
                report.check(
                    not extra,
                    "/readyz tells a stranger nothing else",
                    "it shows " + ", ".join(extra) + " (unset TN_MCP_READYZ_DETAIL)" if extra else "",
                )
        elif answer.status in (403, 404) and not body.get("status"):
            report.note(
                f"GET {path} gets {answer.status} from something in front of the server. "
                "Some platforms keep such paths for themselves"
            )
        else:
            report.check(False, f"GET {path} without a token", f"{answer.status}")


def doors(deployment: Deployment, report: Report) -> None:
    answer = deployment.call("server/discover", token="")
    report.check(answer.status == 401, "no token is refused", str(answer.status))
    answer = deployment.call("server/discover", token="0123456789abcdef" * 4)
    report.check(answer.status == 401, "a wrong token is refused", str(answer.status))
    try:
        answer = deployment.call("server/discover", host="not-this-server.example")
        # A proxy that knows no such name may say 200 with an empty page: what counts is that
        # the server did not answer.
        report.check(
            "result" not in answer.message(), "another name in Host gets no answer", str(answer.status)
        )
    except (OSError, http.client.HTTPException) as error:
        report.check(True, "another name in Host gets no answer", type(error).__name__)


def current_protocol(deployment: Deployment, report: Report) -> list:
    answer = deployment.call("server/discover")
    result = answer.message().get("result") or {}
    versions = result.get("supportedVersions") or []
    detail = ", ".join(versions) if versions else f"{answer.status} {answer.body[:160]!r}"
    if answer.status == 403:
        detail += " (is the name in TN_MCP_ALLOWED_HOSTS, and does the proxy pass Host on?)"
    if not report.check(answer.status == 200 and NEW in versions, "the token and the name are accepted", detail):
        return []
    listed = deployment.call("tools/list").message().get("result") or {}
    tools = [tool["name"] for tool in listed.get("tools", [])]
    report.check(bool(tools), "tools/list", f"{len(tools)} tools")
    return tools


def one_tool(deployment: Deployment, tools: list, report: Report) -> None:
    name = next((n for n in ("list_portals", "list_geo_sources") if n in tools), None)
    if name is None:
        name = next((n for n in tools if n.startswith("list_")), None)
    if name is None:
        report.note("no tool without arguments to call")
        return
    answer = deployment.call("tools/call", {"name": name, "arguments": {}})
    result = answer.message().get("result") or {}
    report.check(
        answer.status == 200 and bool(result.get("content")) and not result.get("isError"),
        f"tools/call {name}",
        f"{len(answer.body)} bytes in {answer.seconds:.1f} s",
    )


def earlier_protocol(deployment: Deployment, hold: float, report: Report) -> None:
    """The handshake of 2025-11-25: a session when the server keeps them, and none otherwise."""
    auth = {"Authorization": "Bearer " + deployment.token}
    answer = deployment.ask(
        "POST",
        "/mcp",
        {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": OLD,
                "capabilities": {},
                "clientInfo": {"name": "check-deployment", "version": "1"},
            },
        },
        auth,
    )
    result = answer.message().get("result") or {}
    if not report.check(
        answer.status == 200 and result.get("protocolVersion") == OLD,
        f"initialize at {OLD}",
        str(answer.status),
    ):
        return
    session = answer.headers.get("Mcp-Session-Id")
    headers = dict(auth, **{"MCP-Protocol-Version": OLD})
    if session:
        headers["Mcp-Session-Id"] = session
    deployment.ask("POST", "/mcp", {"jsonrpc": "2.0", "method": "notifications/initialized"}, headers)
    answer = deployment.ask("POST", "/mcp", {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}, headers)
    tools = (answer.message().get("result") or {}).get("tools") or []
    report.check(
        answer.status == 200 and bool(tools),
        f"tools/list at {OLD}, {'in a session' if session else 'without a session'}",
        f"{answer.status}, {len(tools)} tools",
    )
    if not session:
        answer = deployment.ask("GET", "/mcp", None, dict(headers, Accept="text/event-stream"), timeout=20)
        report.check(
            answer.status in (400, 405),
            "sessions are off, so a GET stream is refused",
            str(answer.status),
        )
        return
    stream(deployment, headers, hold, report)
    answer = deployment.ask("DELETE", "/mcp", None, headers)
    report.check(answer.status in (200, 202, 204), "DELETE ends the session", str(answer.status))
    answer = deployment.ask("POST", "/mcp", {"jsonrpc": "2.0", "id": 3, "method": "tools/list"}, headers)
    report.check(answer.status == 404, "the ended session is gone", str(answer.status))


def stream(deployment: Deployment, headers: dict, hold: float, report: Report) -> None:
    """Open the event stream of a session, and hold it while answering the server's pings."""
    began = time.monotonic()
    connection, response = deployment.start(
        "GET", "/mcp", None, dict(headers, Accept="text/event-stream"), timeout=max(hold, 0) + 100
    )
    kind = response.headers.get("Content-Type") or ""
    try:
        if not report.check(
            response.status == 200 and "text/event-stream" in kind,
            "GET /mcp opens an event stream",
            f"{response.status} {kind} after {time.monotonic() - began:.1f} s",
        ):
            return
        if hold <= 0:
            return
        pings, heard = 0, 0
        while time.monotonic() - began < hold:
            line = response.readline()
            if not line:
                break
            heard += 1
            if line.startswith(b"data:") and b'"ping"' in line:
                pings += 1
                message = json.loads(line[5:])
                deployment.ask(
                    "POST", "/mcp", {"jsonrpc": "2.0", "id": message["id"], "result": {}}, headers
                )
        lasted = time.monotonic() - began
        report.check(
            lasted >= hold,
            f"the stream stays open for {hold:.0f} s",
            f"{lasted:.0f} s, {pings} pings answered",
        )
        if pings == 0 and heard == 0:
            report.check(False, "events arrive while the stream is open", "nothing came: a proxy holds them back")
    except OSError as error:
        report.check(False, f"the stream stays open for {hold:.0f} s", f"{type(error).__name__} after {time.monotonic() - began:.0f} s")
    finally:
        connection.close()


def document(deployment: Deployment, tools: list, portal: str, report: Report) -> None:
    """Find a PDF and an XLS file in the catalogue and read one of each, in the parse worker."""
    if "search_tunisian_open_data" not in tools:
        report.note("this server reads no documents of the catalogues")
        return
    for kind, tool in (("XLS", "read_tabular_resource"), ("PDF", "read_pdf_resource")):
        arguments = {"format": kind, "limit": 10, "portal": portal}
        call = {"name": "search_tunisian_open_data", "arguments": arguments}
        found = deployment.call("tools/call", call).message().get("result") or {}
        last = "the search found none"
        for resource in list(files_of(found.get("structuredContent"), kind))[:5]:
            call = {"name": tool, "arguments": {"resource_id": resource, "portal": portal}}
            answer = deployment.call("tools/call", call)
            result = answer.message().get("result") or {}
            if result and not result.get("isError"):
                report.check(True, f"a {kind} file of {portal} is read", f"{answer.seconds:.1f} s")
                break
            last = text_of(result) or f"HTTP {answer.status}"
        else:
            report.check(False, f"a {kind} file of {portal} is read", last[:300])


def text_of(result: dict) -> str:
    return " ".join(part.get("text", "") for part in result.get("content") or [])


def files_of(value, kind: str):
    """The identifiers of the files in this format, wherever they stand in the answer."""
    if isinstance(value, dict):
        named = value.get("resource_id") or value.get("id")
        if str(value.get("format") or "").upper() == kind and isinstance(named, str):
            yield named
        for inner in value.values():
            yield from files_of(inner, kind)
    elif isinstance(value, list):
        for inner in value:
            yield from files_of(inner, kind)


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("url")
    parser.add_argument("--token-file")
    parser.add_argument("--host")
    parser.add_argument("--hold", type=float, default=0)
    parser.add_argument("--document", nargs="?", const="data-gov-tn", metavar="PORTAL")
    parser.add_argument("--ca")
    parser.add_argument("--wait", type=float, default=0)
    options = parser.parse_args()

    if options.token_file:
        with open(options.token_file, encoding="utf-8") as file:
            lines = [line.strip() for line in file if line.strip() and not line.startswith("#")]
        token = lines[0].split(",")[0] if lines else ""
    else:
        token = os.environ.get("TN_MCP_TOKEN", "").split(",")[0]
    # A token may carry a label in the server's own list. The client sends what follows the sign.
    # A token without a label can itself end in the sign, as one in base64 does.
    labelled = re.fullmatch(r"[A-Za-z0-9_.-]{1,32}=(.{32,})", token)
    token = labelled.group(1) if labelled else token
    if not token:
        sys.exit("give the token in TN_MCP_TOKEN or with --token-file")

    report = Report()
    deployment = Deployment(options.url, token, options.host, options.ca)
    try:
        if options.wait:
            wait_for(deployment, options.wait, report)
        probes(deployment, report)
        doors(deployment, report)
        tools = current_protocol(deployment, report)
        if tools:
            one_tool(deployment, tools, report)
            earlier_protocol(deployment, options.hold, report)
            if options.document:
                document(deployment, tools, options.document, report)
    except ssl.SSLError as error:
        report.check(False, "HTTPS", str(error))
    except (OSError, http.client.HTTPException) as error:
        report.check(False, "the server answers", f"{type(error).__name__}: {error}")
    print("\nEverything asked for works." if not report.failed else f"\n{report.failed} failed.")
    return 1 if report.failed else 0


if __name__ == "__main__":
    sys.exit(main())

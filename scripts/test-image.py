#!/usr/bin/env python3
"""Run a built container image the way the guides run it, and check what they promise.

    python3 scripts/test-image.py tunisia-open-data-mcp:1.9.0
    python3 scripts/test-image.py tunisia-open-data-mcp:1.9.0 --platform linux/arm64
    python3 scripts/test-image.py tunisia-open-data-mcp:1.9.0 --load

It needs Docker and Python 3.9 or later. Nothing leaves the machine: the one check that needs a
portal is answered by a small one in this script. An image for another architecture runs only
where Docker can emulate it (docs/04-ops-reference/hosting/CONTAINER-IMAGE.md).

Checked: what the image holds and for which architecture, its user, that it starts only with a
token, the HTTP behaviour (scripts/check-deployment.py), a token added while it runs, an XLS and a
PDF file read in the parse worker, a clean stop, and that the volume for the cache is usable.

With --load it measures instead: 1, 4 and 16 clients ask without a pause for the tool list and for
two documents as ministries publish them, within --memory and --cpus. It prints how long answers
took, how many calls the limit per token refused, and the most memory the container used. The
server keeps a sheet once it has read it, so the XLS lines are answers from memory. It reads a PDF
again for every call, so the PDF lines are the ones that show the work of reading a document.
"""

from __future__ import annotations

import argparse
import collections
import http.server
import io
import json
import os
import pathlib
import re
import secrets
import shutil
import statistics
import subprocess
import sys
import tarfile
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
deployment_check = __import__("check-deployment")

USER = "65532:65532"
MAIN = "tn-opendata-mcp"
HOST = "mcp.example.org"
HARDENED = [
    "--read-only", "--cap-drop", "ALL", "--security-opt", "no-new-privileges:true",
    "--pids-limit", "256",
]
# Two files of the culture catalogue: the tool that reads one, its number, the number of its
# dataset, and the fixture that the portal in this script sends in its place.
FILES = {
    "XLS": (
        "read_tabular_resource", "b2421e27-6ec5-4c0c-a580-3118c0d60ba1",
        "506f7cc5-f3a4-4963-be08-7f0dfb4360dc", "fixtures/geo/rainfall-stations.xls",
    ),
    "PDF": (
        "read_pdf_resource", "28bfc69a-8344-4d41-96da-292408d7243d",
        "a9ca2c54-cfc0-4baa-b494-32006ce6944b", "fixtures/pdf/rapport_minimal_2026-12-18.pdf",
    ),
}
# What --load sends in their place: a month's figures of the finance ministry, as published.
PUBLISHED = {
    "XLS": "fixtures/publications/finances/service-dette-2026-07-31.xls",
    "PDF": "fixtures/publications/finances/bulletin-2025-12.pdf",
}
CULTURE = "http://www.openculture.gov.tn"
MACHINES = {"amd64": 62, "arm64": 183}


def docker(*arguments, check=True, **options):
    done = subprocess.run(["docker", *arguments], capture_output=True, text=True, **options)
    if check and done.returncode:
        raise RuntimeError(f"docker {' '.join(arguments[:3])}: {done.stderr.strip()[-400:]}")
    return done


def file_address(kind: str) -> str:
    _, file, dataset, _ = FILES[kind]
    return f"{CULTURE}/dataset/{dataset}/resource/{file}/download/file.{kind.lower()}"


def catalogue(path: str) -> dict:
    """The page of one dataset, or the list of both, as the portal publishes them."""
    graph = []
    for kind, (_, file, dataset, _) in FILES.items():
        if path != "/catalog.jsonld" and dataset not in path:
            continue
        dataset = f"{CULTURE}/dataset/{dataset}"
        file = f"{dataset}/resource/{file}"
        graph += [
            {"@id": dataset, "@type": "dcat:Dataset", "dct:identifier": dataset.rsplit("/", 1)[-1],
             "dct:title": kind, "dcat:distribution": {"@id": file},
             "dct:modified": {"@type": "xsd:dateTime", "@value": "2027-01-01T00:00:00"}},
            {"@id": file, "@type": "dcat:Distribution", "dct:format": kind, "dct:title": kind,
             "dcat:accessURL": {"@id": file_address(kind)}},
        ]
    return {"@context": {}, "@graph": graph}


def interface(action: str, query: str):
    """The same through the catalogue's interface."""
    if action == "status_show":
        return {"ckan_version": "2.9.5", "site_url": CULTURE, "extensions": ["datastore"]}
    for kind, (_, file, dataset, _) in FILES.items():
        resource = {"id": file, "package_id": dataset, "format": kind, "url": file_address(kind), "name": kind}
        if action == "resource_show" and file in query:
            return resource
        if action == "package_show" and dataset in query:
            return {"id": dataset, "name": kind.lower(), "title": kind, "resources": [resource]}
    return None


class Portal(http.server.BaseHTTPRequestHandler):
    """A proxy that answers for the culture catalogue, by its open pages and by its interface."""

    def do_GET(self):
        path, _, query = self.path.removeprefix(CULTURE).partition("?")
        body, kind, status = None, "application/json", 200
        if "/action/" in path:
            result = interface(path.rsplit("/", 1)[-1], query)
            body = result and json.dumps({"success": True, "result": result}).encode()
        elif path.endswith(".jsonld"):
            body = json.dumps(catalogue(path)).encode()
        else:
            for name, (_, _, _, fixture) in FILES.items():
                if CULTURE + path == file_address(name):
                    body, kind = (ROOT / fixture).read_bytes(), "application/octet-stream"
        if body is None:
            body, status = b"{}", 404
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *arguments):
        pass


class Image:
    def __init__(self, name: str, platform: str | None, report):
        self.name, self.report = name, report
        self.platform = ["--platform", platform] if platform else []
        self.started: list = []
        facts = json.loads(docker("image", "inspect", *self.platform, name).stdout)[0]
        self.architecture, self.config = facts["Architecture"], facts["Config"]
        self.programs: list = []

    def run(self, *arguments, **options):
        return docker("run", "--rm", *self.platform, *arguments, check=False, **options)

    def start(self, *options, program=MAIN):
        name = "test-image-" + secrets.token_hex(4)
        self.started.append(name)
        docker(
            "run", "--detach", "--name", name, *self.platform, *HARDENED,
            "--publish", "127.0.0.1::8080", "--env", f"TN_MCP_ALLOWED_HOSTS={HOST}",
            "--entrypoint", "/" + program, *options, self.name,
        )
        for _ in range(60):
            port = docker("port", name, "8080", check=False).stdout.strip().rsplit(":", 1)[-1]
            if port and self.ready(port):
                return name, port
            time.sleep(0.5)
        raise RuntimeError("the server did not start: " + docker("logs", name).stderr[-600:])

    @staticmethod
    def ready(port):
        try:
            return deployment_check.Deployment(f"http://127.0.0.1:{port}", "", HOST, None).ask("GET", "/readyz", timeout=5).status == 200
        except OSError:
            return False

    def close(self):
        for name in self.started:
            docker("rm", "--force", "--volumes", name, check=False)


def contents(image: Image) -> None:
    """Every file in the image is one it is meant to hold, and no setting carries a secret."""
    report = image.report
    made = docker("create", *image.platform, image.name).stdout.strip()
    try:
        raw = subprocess.run(["docker", "export", made], capture_output=True, check=True).stdout
    finally:
        docker("rm", made)
    expected = {
        "etc/ssl/certs/ca-certificates.crt", "LICENSE", "DATA-NOTICES.txt", "THIRD-PARTY-NOTICES.txt",
        # Docker adds these three, empty, to every container.
        "etc/hostname", "etc/hosts", "etc/resolv.conf", ".dockerenv", "dev/console",
    }
    strange, wrong, open_files = [], [], []
    with tarfile.open(fileobj=io.BytesIO(raw)) as tree:
        for entry in tree:
            name = entry.name.lstrip("./") if entry.name != ".dockerenv" else entry.name
            if re.fullmatch(r"tn-[a-z-]+-mcp", name):
                image.programs.append(name)
                head = tree.extractfile(entry).read(20)
                if head[:4] != b"\x7fELF" or int.from_bytes(head[18:20], "little") != MACHINES.get(image.architecture):
                    wrong.append(name)
                if entry.mode & 0o7777 != 0o755 or entry.uid != 0:
                    open_files.append(name)
            elif not entry.isdir() and name not in expected and not (name == "etc/mtab" and entry.issym()):
                strange.append(name)
            elif name == "var/cache/tn-mcp":
                report.check((entry.uid, entry.mode & 0o777) == (65532, 0o700), "the cache folder is the server's alone")
    image.programs.sort()
    report.check(bool(image.programs), "programs in the image", str(len(image.programs)))
    report.check(not wrong, f"each is built for {image.architecture}", ", ".join(wrong))
    report.check(not open_files, "the server's user cannot change them", ", ".join(open_files))
    report.check(not strange, "nothing else is in the image", ", ".join(strange[:5]))
    report.check(image.config.get("User") == USER, "it does not run as root", image.config.get("User") or "root")
    settings = image.config.get("Env") or []
    texts = settings + [f"{k}={v}" for k, v in (image.config.get("Labels") or {}).items()]
    history = docker("history", "--no-trunc", "--format", "{{.CreatedBy}}", *image.platform, image.name).stdout
    secret = re.compile(r"(TOKEN|SECRET|PASSWORD|KEY)\w*\s*=\s*\S", re.I)
    report.check(not secret.search("\n".join(texts) + history), "no credential in its settings or its history")
    lax = [s for s in settings if s.startswith(("TN_REFUSE_PLAINTEXT", "TN_LOG_UNTRUSTED", "TN_MCP_READYZ_DETAIL", "TN_MCP_AUTH"))]
    report.check(not lax, "no safety setting is changed", ", ".join(lax))


def versions(image: Image) -> None:
    said = {}
    for program in image.programs:
        said[program] = image.run("--entrypoint", "/" + program, image.name, "--version").stdout.strip()
    good = [p for p, v in said.items() if re.fullmatch(re.escape(p) + r" \d+\.\d+\.\d+\S*", v)]
    image.report.check(len(good) == len(said), "every program starts and names its version", ", ".join(sorted({v.split(" ")[-1] for v in said.values()})))


def refusals(image: Image) -> None:
    """It does not start without a token, with a short one, or with a file others can change."""
    for what, options in (
        ("no token", []),
        ("a token of 12 characters", ["--env", "TN_MCP_TOKEN=abcdefghijkl"]),
        ("the removed public mode", ["--env", "TN_MCP_AUTH=public", "--env", "TN_MCP_TOKEN=" + "a1" * 32]),
    ):
        try:
            done = image.run(*options, image.name, timeout=30)
            image.report.check(done.returncode != 0, f"it refuses to start with {what}", f"exit {done.returncode}")
        except subprocess.TimeoutExpired:
            image.report.check(False, f"it refuses to start with {what}", "it runs")


def beside_a_portal(image: Image, tokens: pathlib.Path, listed: str):
    """Start the main server with this token list and the portal of this script."""
    tokens.write_text(listed, encoding="utf-8")
    tokens.chmod(0o400)
    os.chown(tokens, 65532, 65532)
    portal = http.server.ThreadingHTTPServer(("0.0.0.0", 0), Portal)
    threading.Thread(target=portal.serve_forever, daemon=True).start()
    name, port = image.start(
        "--volume", f"{tokens}:/run/secrets/mcp_tokens:ro",
        "--env", "TN_MCP_TOKEN_FILE=/run/secrets/mcp_tokens",
        "--add-host", "portal.test:host-gateway",
        "--env", f"HTTP_PROXY=http://portal.test:{portal.server_port}",
        # Only for the portal in this script: the culture catalogue has no HTTPS.
        "--env", "TN_REFUSE_PLAINTEXT=0",
    )
    return name, f"http://127.0.0.1:{port}", portal


def question(kind: str):
    """The call that reads the file of this kind."""
    tool, resource, _, _ = FILES[kind]
    return {"name": tool, "arguments": {"resource_id": resource, "portal": "openculture"}}


def served(image: Image, folder: pathlib.Path) -> None:
    """The HTTP behaviour, a token added while it runs, two documents, and a clean stop."""
    report, first, second = image.report, secrets.token_hex(32), secrets.token_hex(32)
    tokens = folder / "mcp_tokens"
    name, url, portal = beside_a_portal(image, tokens, f"first={first}\n")
    deployment = deployment_check.Deployment(url, first, HOST, None)
    deployment_check.probes(deployment, report)
    deployment_check.doors(deployment, report)
    tools = deployment_check.current_protocol(deployment, report)
    deployment_check.one_tool(deployment, tools, report)
    deployment_check.earlier_protocol(deployment, 0, report)

    with open(tokens, "a", encoding="utf-8") as file:
        file.write(f"second={second}\n")
    began = time.monotonic()
    while time.monotonic() - began < 20 and deployment.call("server/discover", token=second).status != 200:
        time.sleep(1)
    waited = time.monotonic() - began
    report.check(waited < 20, "a token added to the file works without a restart", f"after {waited:.0f} s")

    for kind in FILES:
        answer = deployment.call("tools/call", question(kind))
        result = answer.message().get("result") or {}
        good = bool(result.get("structuredContent")) and not result.get("isError")
        detail = f"{answer.seconds:.1f} s" if good else deployment_check.text_of(result)[:300]
        report.check(good, f"a {kind} file is read in the parse worker", detail)
    portal.shutdown()

    logs = docker("logs", name)
    written = logs.stdout + logs.stderr
    report.check(first not in written and second not in written, "no token is in the log")
    report.check(all(line.startswith("{") for line in logs.stderr.splitlines() if line.strip()), "every line of the log is JSON")
    began = time.monotonic()
    docker("stop", "-t", "45", name)
    state = json.loads(docker("inspect", name).stdout)[0]["State"]
    report.check(state["ExitCode"] == 0 and not state["OOMKilled"], "it stops cleanly on SIGTERM", f"exit {state['ExitCode']} after {time.monotonic() - began:.1f} s")


def cache(image: Image) -> None:
    """The statistics server takes a new volume as its cache, and finds it again."""
    if "tn-ins-mcp" not in image.programs:
        image.report.note("tn-ins-mcp is not in this image, so its cache volume is not tried")
        return
    volume = "test-image-" + secrets.token_hex(4)
    try:
        for when in ("a new volume", "the same volume, by the next container"):
            name, _ = image.start(
                "--volume", f"{volume}:/var/cache/tn-mcp", "--env", "TN_INS_CACHE_DIR=/var/cache/tn-mcp",
                "--env", "TN_MCP_TOKEN=" + secrets.token_hex(32), program="tn-ins-mcp",
            )
            logs = docker("logs", name).stderr
            bad = [line for line in logs.splitlines() if "cache" in line.lower() and '"WARN"' in line]
            image.report.check(not bad, f"tn-ins-mcp uses {when}", bad[0][:300] if bad else "")
            docker("stop", "-t", "45", name)
    finally:
        image.close()
        docker("volume", "rm", "--force", volume, check=False)


def most_memory(container: str):
    """The most memory the container has held, in MiB, from the system's own count."""
    whole = docker("inspect", "--format", "{{.Id}}", container).stdout.strip()
    for count in ("memory.peak", "memory.max_usage_in_bytes"):
        for file in pathlib.Path("/sys/fs/cgroup").rglob(f"*{whole}*/{count}"):
            return int(file.read_text()) / 2**20
    return None


def load(image: Image, folder: pathlib.Path, seconds: float = 8) -> None:
    """Measure the server under several clients that never pause, each with a token of its own."""
    for kind, fixture in PUBLISHED.items():
        FILES[kind] = (*FILES[kind][:3], fixture)
    tokens = [secrets.token_hex(32) for _ in range(16)]
    listed = "".join(f"client{number}={token}\n" for number, token in enumerate(tokens))
    name, url, portal = beside_a_portal(image, folder / "mcp_tokens", listed)
    kinds = ["tool list", *FILES]
    print(f"{'clients':>7}  {'asked for':9}  {'answered':>8}  {'median':>8}  {'19 of 20':>8}  {'refused':>7}  {'failed':>6}")
    for clients in (1, 4, 16):
        seen: list = []
        end = time.monotonic() + seconds

        def ask(number: int, end=end, seen=seen) -> None:
            deployment = deployment_check.Deployment(url, tokens[number], HOST, None)
            turn = number
            while time.monotonic() < end:
                kind = kinds[turn % len(kinds)]
                if kind in FILES:
                    answer = deployment.call("tools/call", question(kind))
                else:
                    answer = deployment.call("tools/list")
                if answer.status == 429:
                    outcome = "refused"
                    time.sleep(0.2)
                else:
                    result = (answer.message() or {}).get("result") or {}
                    good = answer.status == 200 and bool(result) and not result.get("isError")
                    outcome = "answered" if good else "failed"
                    turn += 1
                seen.append((kind, outcome, answer.seconds))

        crowd = [threading.Thread(target=ask, args=(number,)) for number in range(clients)]
        for one in crowd:
            one.start()
        for one in crowd:
            one.join()
        for kind in kinds:
            counts = collections.Counter(outcome for asked, outcome, _ in seen if asked == kind)
            took = sorted(time_ for asked, outcome, time_ in seen if (asked, outcome) == (kind, "answered"))
            middle = f"{statistics.median(took):.3f} s" if took else "-"
            slow = f"{took[int(0.95 * (len(took) - 1))]:.3f} s" if took else "-"
            print(f"{clients:>7}  {kind:9}  {len(took):>8}  {middle:>8}  {slow:>8}  {counts['refused']:>7}  {counts['failed']:>6}")
            image.report.failed += bool(counts["failed"])
    portal.shutdown()
    most, state = most_memory(name), json.loads(docker("inspect", name).stdout)[0]["State"]
    print(f"\nMost memory held: {most:.0f} MiB" if most else "\nThe system does not say how much memory was held")
    image.report.check(state["Running"] and not state["OOMKilled"], "the server is still running")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("image")
    parser.add_argument("--platform", help="such as linux/arm64, when the name holds several")
    parser.add_argument("--load", action="store_true", help="measure under several clients, and check nothing else")
    parser.add_argument("--memory", default="2g", help="the limit of every container (2g)")
    parser.add_argument("--cpus", default="2", help="the processors of every container (2)")
    options = parser.parse_args()
    HARDENED.extend(["--memory", options.memory, "--memory-swap", options.memory, "--cpus", options.cpus])
    if not shutil.which("docker"):
        sys.exit("docker is not installed")
    if os.geteuid() != 0:
        sys.exit("run it with sudo: the token file must belong to the container's user")
    report = deployment_check.Report()
    image = Image(options.image, options.platform, report)
    print(f"{options.image}, linux/{image.architecture}\n", flush=True)
    try:
        with tempfile.TemporaryDirectory() as folder:
            os.chmod(folder, 0o711)
            within = pathlib.Path(folder)
            checks = (contents, versions, refusals, lambda i: served(i, within), cache)
            for step in (lambda i: load(i, within),) if options.load else checks:
                step(image)
    except (RuntimeError, OSError) as error:
        report.check(False, "the checks ran to the end", str(error))
    finally:
        image.close()
    passes = "Every call was answered or refused by a limit." if options.load else "The image passes."
    print(f"\n{passes}" if not report.failed else f"\n{report.failed} failed.")
    return 1 if report.failed else 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Save what a list of Tunisian sites publishes, from a connection in Tunisia.

  python3 scripts/record-tunisian-sites.py sites.txt FOLDER    read the sites, save into FOLDER
  python3 scripts/record-tunisian-sites.py --check             test the script here, without the internet

Many Tunisian public sites answer only inside Tunisia, and this project is developed abroad. So a
person in Tunisia runs this once and sends the folder back (docs/01-program/OWNER-ACTIONS.md,
OA-62). It needs Python 3.9 or later and nothing else, and takes about ten minutes for 90 sites.

sites.txt has one address per line, such as https://www.example.tn or http://www.example.tn. For
each site the script reads /robots.txt first and does what it says. Then it reads the front page,
the page with the terms when the front page links one, and up to five pages whose link speaks of
maps or data. It follows no other link, signs in nowhere, and never turns certificate checks off:
a site whose certificate does not verify is asked over plain HTTP, and the reason is written down.
It waits two seconds between two requests to one site.

FOLDER gets one folder per site with the pages as they came, `requests.tsv` with the status, size
and SHA-256 of each, and `links.tsv` with the addresses of map services and data files that the
pages link. None of those files is downloaded. Run it again with the same FOLDER to go on after an
interruption: a site that is complete is not asked again.
"""
import concurrent.futures
import hashlib
import html.parser
import http.server
import pathlib
import re
import ssl
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import urllib.robotparser

AGENT = "open-data-probe/1.0"
PAUSE = 2.0
MOST_BYTES = 3_000_000
MOST_PAGES = 5
AT_ONCE = 8

TERMS = re.compile(
    r"mentions?.l[eé]gales|conditions?.(g[eé]n[eé]rales|d.utilisation|de.r[eé]utilisation)|licen[cs]e"
    r"|termes?.d.utilisation|terms|copyright|شروط|حقوق|قانونية",
    re.I,
)
PLACES = re.compile(
    r"carte|cartograph|\bsig\b|\bgis\b|g[eé]o.?portail|g[eé]ograph|open.?data|donn[eé]es.ouvertes"
    r"|donn[eé]es|data|statisti|خريط|خرائط|بيانات|معطيات|إحصائ",
    re.I,
)
LAYERS = re.compile(
    r"/arcgis/|FeatureServer|MapServer|ImageServer|geoserver|mapserver|service=w(ms|fs|mts)|/w(ms|fs|mts)\b"
    r"|\.(geojson|kml|kmz|gpkg|shp|gml|gpx|csv|tsv|xlsx?|ods|json|zip|rar)(\?|$)"
    r"|arcgis\.com|google\.[a-z.]+/maps/d/|umap\.openstreetmap|qgis|leaflet|mapbox",
    re.I,
)


class Links(html.parser.HTMLParser):
    """Every address a page names, each with the words of its link."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.found, self.open = [], None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        for name in ("href", "src", "data-src", "data-url"):
            if attrs.get(name):
                words = attrs.get("title") or attrs.get("alt") or ""
                self.found.append([attrs[name].strip(), words, tag])
                if tag == "a" and name == "href":
                    self.open = self.found[-1]

    def handle_data(self, data):
        if self.open is not None:
            self.open[1] += " " + data

    def handle_endtag(self, tag):
        if tag == "a":
            self.open = None


def get(url, pause):
    """One GET. Returns the status or the reason there is none, the address in the end, and the bytes."""
    time.sleep(pause)
    request = urllib.request.Request(
        url, headers={"User-Agent": AGENT, "Accept": "text/html,text/plain,*/*;q=0.5"}
    )
    try:
        with urllib.request.urlopen(request, timeout=40) as answer:
            return str(answer.status), answer.geturl(), answer.read(MOST_BYTES)
    except urllib.error.HTTPError as error:
        return str(error.code), url, error.read(MOST_BYTES)
    except urllib.error.URLError as error:
        reason = error.reason
        if isinstance(reason, ssl.SSLCertVerificationError):
            return "certificate: " + reason.verify_message, url, b""
        return "no answer: " + (str(reason) or type(reason).__name__), url, b""
    except (OSError, ValueError) as error:
        return "no answer: " + (str(error) or type(error).__name__), url, b""


def text_of(body):
    found = re.search(rb"charset=[\"']?([\w-]+)", body[:3000])
    for name in ([found.group(1).decode("ascii")] if found else []) + ["utf-8", "windows-1256"]:
        try:
            return body.decode(name)
        except (LookupError, UnicodeDecodeError):
            continue
    return body.decode("latin-1")


class Site:
    def __init__(self, address, folder, pause):
        parts = urllib.parse.urlsplit(address if "://" in address else "https://" + address)
        self.base, self.host = f"{parts.scheme}://{parts.netloc}", parts.netloc
        self.folder, self.pause = folder / self.host.replace(":", "_"), pause
        self.rows, self.links, self.rules = [], [], None

    def allowed(self, url):
        return self.rules is None or self.rules.can_fetch(AGENT, url)

    def read(self, url, name):
        status, end, body = get(url, self.pause)
        if body:
            (self.folder / name).write_bytes(body)
        self.rows.append([self.host, url, status, end if end != url else "", len(body), hashlib.sha256(body).hexdigest() if body else "", name if body else ""])
        return status, end, body

    def robots(self):
        status, _, body = self.read(self.base + "/robots.txt", "robots.txt")
        if status.startswith("certificate") and self.base.startswith("https:"):
            self.base = "http:" + self.base[len("https:"):]
            status, _, body = self.read(self.base + "/robots.txt", "robots.txt")
        text = text_of(body)
        if status == "200" and re.search(r"^\s*(user-agent|disallow|allow)\s*:", text, re.I | re.M):
            self.rules = urllib.robotparser.RobotFileParser()
            self.rules.parse(text.splitlines())
        # RFC 9309: a robots file that answers with a server error closes the site.
        return not status.startswith(("5", "no answer", "certificate"))

    def links_of(self, page, body):
        parser = Links()
        parser.feed(text_of(body))
        for target, words, tag in parser.found:
            try:
                url = urllib.parse.urldefrag(urllib.parse.urljoin(page, target))[0]
            except ValueError:
                continue
            if url.startswith(("http://", "https://")):
                yield url, " ".join(words.split())[:160], tag

    def record(self):
        self.folder.mkdir(parents=True, exist_ok=True)
        if not self.robots():
            return self.finish("the robots file could not be read, so nothing else was asked")
        front = self.base + "/"
        if not self.allowed(front):
            return self.finish("closed by its robots file")
        status, page, body = self.read(front, "front.html")
        if status != "200":
            return self.finish("the front page did not answer with a page")
        found = list(self.links_of(page, body))
        here = {self.host, urllib.parse.urlsplit(page).netloc}
        pages = [(u, w) for u, w, tag in found if tag == "a" and urllib.parse.urlsplit(u).netloc in here and not LAYERS.search(u)]
        terms = next((u for u, w in pages if TERMS.search(w) or TERMS.search(u)), None)
        wanted = [("terms.html", terms)] if terms else []
        seen = {front, page, terms}
        for url, words in pages:
            if url not in seen and (PLACES.search(words) or PLACES.search(urllib.parse.urlsplit(url).path)):
                seen.add(url)
                wanted.append((f"page{len(wanted) + 1}.html", url))
            if len(wanted) >= MOST_PAGES + bool(terms):
                break
        for name, url in wanted:
            if not self.allowed(url):
                self.rows.append([self.host, url, "closed by the robots file", "", 0, "", ""])
                continue
            status, page, body = self.read(url, name)
            if status == "200":
                found += self.links_of(page, body)
        kept = {}
        for url, words, _ in found:
            if LAYERS.search(url):
                kept.setdefault(url, words)
        self.links = [[self.host, url, words] for url, words in sorted(kept.items())]
        return self.finish("read, and its terms page" if terms else "read, and no terms page linked")

    def finish(self, outcome):
        write(self.folder / "requests.tsv", [["host", "address", "status", "ended_at", "bytes", "sha256", "file"]] + self.rows)
        write(self.folder / "links.tsv", [["host", "address", "words"]] + self.links)
        (self.folder / "outcome.txt").write_text(outcome + "\n", encoding="utf-8")
        return self.host, outcome, len(self.links)


def write(path, rows):
    lines = ["\t".join(re.sub(r"[\t\r\n]+", " ", str(cell)) for cell in row) for row in rows]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def record(addresses, folder, pause=PAUSE):
    folder.mkdir(parents=True, exist_ok=True)
    sites = [Site(address, folder, pause) for address in addresses]
    todo = [site for site in sites if not (site.folder / "outcome.txt").exists()]
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as pool:
        for done in concurrent.futures.as_completed([pool.submit(site.record) for site in todo]):
            host, outcome, links = done.result()
            print(f"{host}: {outcome}; {links} addresses of layers or files", flush=True)
    for name in ("requests.tsv", "links.tsv"):
        rows = []
        for site in sites:
            lines = (site.folder / name).read_text(encoding="utf-8").splitlines()
            rows += lines if not rows else lines[1:]
        (folder / name).write_text("\n".join(rows) + "\n", encoding="utf-8")
    return sites


def check():
    """Record four local sites and compare what was asked and saved with what the rules want."""
    asked = []
    pages = {
        "/robots.txt": "User-agent: *\nDisallow: /admin/\n",
        "/": '<a href="/mentions-legales">Mentions légales</a> <a href="/cartes">Cartes</a>'
        '<a href="/admin/donnees">Données</a> <a href="/contact">Contact</a>'
        '<a href="https://maps.example/arcgis/rest/services/eau/FeatureServer">Eau</a>'
        '<a href="/files/puits.csv">Puits</a>',
        "/mentions-legales": "Réutilisation libre",
        "/cartes": '<a href="/files/zones.geojson">Zones</a>',
    }

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            kind = kinds[self.server.server_port]
            asked.append((kind, self.path))
            body, status = pages.get(self.path), 200
            if kind == "closed" and self.path == "/robots.txt":
                body = "User-agent: *\nDisallow: /\n"
            elif kind == "broken":
                body, status = "broken", 500
            elif kind == "no robots file" and self.path == "/robots.txt":
                body = None
            if body is None:
                body, status = "none", 404
            data = body.encode()
            self.send_response(status)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *args):
            pass

    # One port for each site, and not one address: macOS answers on 127.0.0.1 alone.
    kinds, servers = {}, []
    for kind in ("open", "closed", "broken", "no robots file"):
        servers.append(http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler))
        kinds[servers[-1].server_port] = kind
        threading.Thread(target=servers[-1].serve_forever, daemon=True).start()
    hosts = [f"http://127.0.0.1:{port}" for port in kinds]
    wrong = []

    def expect(what, got, want):
        if got != want:
            wrong.append(f"{what}: {got!r}, expected {want!r}")

    with tempfile.TemporaryDirectory() as name:
        folder = pathlib.Path(name)
        record(hosts, folder, pause=0)
        expect("the open site", [p for k, p in asked if k == "open"], ["/robots.txt", "/", "/mentions-legales", "/cartes"])
        expect("the closed site", [p for k, p in asked if k == "closed"], ["/robots.txt"])
        expect("the broken site", [p for k, p in asked if k == "broken"], ["/robots.txt"])
        expect("no robots file", ("no robots file", "/") in asked, True)
        links = (folder / f"127.0.0.1_{servers[0].server_port}" / "links.tsv").read_text(encoding="utf-8").splitlines()[1:]
        expect("the layers", sorted(line.split("\t")[1].split("/")[-1] for line in links), ["FeatureServer", "puits.csv", "zones.geojson"])
        before = len(asked)
        record(hosts, folder, pause=0)
        expect("a second run asks nothing", len(asked), before)
    for server in servers:
        server.shutdown()
    for line in wrong:
        print("FAIL", line)
    print("the recorder follows its rules" if not wrong else f"{len(wrong)} rules broken")
    return 1 if wrong else 0


def main(arguments):
    if arguments == ["--check"]:
        return check()
    if len(arguments) != 2 or arguments[0].startswith("-"):
        print(__doc__)
        return 2
    lines = pathlib.Path(arguments[0]).read_text(encoding="utf-8").splitlines()
    addresses = [line.split()[0] for line in lines if line.strip() and not line.startswith("#")]
    sites = record(addresses, pathlib.Path(arguments[1]))
    print(f"\n{len(sites)} sites are in {arguments[1]}. Send the whole folder back.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

#!/usr/bin/env python3
"""Which sources answer in Tunisia, and which answer abroad?

  python3 scripts/probe-from-tunisia.py            prints a Markdown table; changes nothing
  python3 scripts/probe-from-tunisia.py URL ...    the same for these addresses
  python3 scripts/probe-from-tunisia.py --ladder            where each site of the programs answers from, as TSV
  python3 scripts/probe-from-tunisia.py --ladder HOST ...   the same for these hosts
  python3 scripts/probe-from-tunisia.py --check             test the ladder on recorded answers, offline

Several Tunisian sites answer a network in Tunisia and not one abroad. This project is developed
abroad, so a site that gives it no answer may be working. This script asks Globalping
(https://globalping.io), a public measurement network, to send one GET to each address from its
probe in Tunisia and one from France. docs/07-reference/REVERIFY-2027-01-01.md quotes its output.

Globalping needs no account for up to 250 requests an hour. It sends GET, not POST, and returns at
most the first 10,000 characters, so it shows whether a site answers and is no way to read one.
Everything asked through it can be seen by others: pass public addresses only.

Exits 0 when every address was asked, whatever it answered, and 1 otherwise.

The ladder decides whether a site is unreachable or refuses some networks. It climbs one step at a
time: does the name exist, does the host answer this machine, France, Tunisia, and Tunisia without
TLS. Each step asks for /robots.txt and nothing else, so no content is read, and it stops at a
robots file that closes the whole site. docs/06-runbooks/reach-ladder.md explains the outcomes.
It exits 0 when hosts do not answer, because that is its finding. A step that could not be asked is
written as "not asked". Globalping's free limit is enough for about 80 hosts an hour. Without a host
it asks every site that the programs read and the six that answered nobody on 1 and 2 January 2027;
.github/workflows/portal-drift.yml runs it so every week.
"""
import concurrent.futures
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.globalping.io/v1/measurements"
AGENT = "open-data-probe/1.0"
HEADERS = {"Content-Type": "application/json", "User-Agent": AGENT}
NAMES = "https://dns.google/resolve?type=A&name="
COUNTRIES = ("TN", "FR")
SOURCES = [
    "https://catalog.data.gov.tn/api/3/action/package_search?rows=0",
    "https://catalog.agridata.tn/api/3/action/package_search?rows=0",
    "https://catalogue-data.transport.tn/api/3/action/package_search?rows=0",
    "http://www.openculture.gov.tn/catalog.jsonld?page=4",
    "http://dataportal.ins.tn/",
    "https://www.environnement.gov.tn/open-data",
    "https://opendata.interieur.gov.tn/",
    "https://www.finances.gov.tn/fr",
    "https://www.energiemines.gov.tn/fr/tc/publications/",
    "https://www.onagri.nat.tn/Marche-de-gros-bir-el-kasaa/fr/62",
]

# The sites that `--ladder` asks when it is given none.
READ_BY_THE_PROGRAMS = [
    "catalog.agridata.tn",
    "catalog.data.gov.tn",
    "catalogue-data.transport.tn",
    "data.transport.tn",
    "dataportal.ins.tn",
    "openculture.gov.tn",
    "opendata.interieur.gov.tn",
    "registre.data.gov.tn",
    "s3-data.transport.tn",
    "www.bct.gov.tn",
    "www.commune-jendouba.gov.tn",
    "www.commune-metouia.gov.tn",
    "www.energiemines.gov.tn",
    "www.environnement.gov.tn",
    "www.finances.gov.tn",
    "www.ins.tn",
    "www.marchespublics.gov.tn",
    "www.onagri.nat.tn",
    "www.openculture.gov.tn",
    "www.watchwater.tn",
]
# No program reads these. They answered from nowhere, Tunisia included, and are asked again.
SILENT_SO_FAR = [
    "sigapal.tn",
    "tn-grin.nat.tn",
    "www.cpscl.com.tn",
    "www.recettemunicipale.gov.tn",
    "www.snit.com.tn",
    "www.sonede.com.tn",
]


def call(url, body=None):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(url, data, HEADERS)
    with urllib.request.urlopen(request, timeout=30) as answer:
        return json.load(answer)


def measure(url, country):
    """One GET from a probe in one country: when it was asked, and the result or why it was not."""
    parts = urllib.parse.urlsplit(url)
    request = {"host": parts.hostname, "path": parts.path or "/", "method": "GET"}
    if parts.query:
        request["query"] = parts.query
    body = {
        "type": "http",
        "target": parts.hostname,
        "locations": [{"country": country}],
        "limit": 1,
        "measurementOptions": {"protocol": parts.scheme.upper(), "request": request},
    }
    try:
        address = f"{API}/{call(API, body)['id']}"
        for _ in range(40):
            time.sleep(1)
            measured = call(address)
            if measured["status"] != "in-progress":
                break
        return measured["createdAt"], measured["results"][0]["result"]
    except urllib.error.HTTPError as error:
        return None, f"not asked: {error.code} {error.read()[:120].decode(errors='replace')}"
    except (OSError, KeyError, IndexError, ValueError) as error:
        return None, f"not asked: {error}"


def ask(url, country):
    """What one address answered a probe in one country, in words."""
    at, result = measure(url, country)
    if at is None:
        return None, result
    if result.get("statusCode") is None:
        return at, "no answer: " + " ".join(result.get("rawOutput", "").split())[:90]
    certificate = (result.get("tls") or {}).get("error")
    note = f", certificate: {certificate}" if certificate else ""
    return at, f"{result['statusCode']}{note}"


# --- The ladder ---------------------------------------------------------------------------------


def closes_the_site(robots):
    """Whether a robots file closes every path to every program."""
    agents, rules, closed, opened = [], False, False, False
    for line in robots.splitlines():
        field, colon, value = line.split("#")[0].partition(":")
        field, value = field.strip().lower(), value.strip()
        if not colon:
            continue
        if field == "user-agent":
            agents, rules = ([] if rules else agents) + [value], False
        elif field in ("allow", "disallow"):
            rules = True
            if "*" in agents:
                closed |= field == "disallow" and value == "/"
                opened |= field == "allow" and value != ""
    return closed and not opened


def name_exists(host):
    """Whether public DNS knows the name. None when the question could not be asked."""
    try:
        request = urllib.request.Request(NAMES + urllib.parse.quote(host), headers={"User-Agent": AGENT})
        with urllib.request.urlopen(request, timeout=15) as answer:
            return bool(json.load(answer).get("Answer"))
    except (OSError, ValueError):
        return None


def from_here(url):
    """The same question from this machine: a result of the form Globalping gives."""
    try:
        request = urllib.request.Request(url, headers={"User-Agent": AGENT})
        with urllib.request.urlopen(request, timeout=20) as answer:
            return {"statusCode": answer.status, "rawBody": answer.read(60_000).decode(errors="replace")}
    except urllib.error.HTTPError as error:
        return {"statusCode": error.code}
    except OSError as error:
        return {"statusCode": None, "rawOutput": str(error)}


def climb(host, exists=name_exists, here=from_here, probe=measure):
    """One row: the name, what each step answered, and the outcome."""
    found = exists(host)
    if not found:
        outcome = "not asked" if found is None else "no such name"
        return [host, outcome, "-", "-", "-", "-"]
    steps = [
        ("here", lambda: here(f"https://{host}/robots.txt")),
        ("France", lambda: probe(f"https://{host}/robots.txt", "FR")[1]),
        ("Tunisia", lambda: probe(f"https://{host}/robots.txt", "TN")[1]),
        ("Tunisia, plain HTTP", lambda: probe(f"http://{host}/robots.txt", "TN")[1]),
    ]
    cells = dict.fromkeys((name for name, _ in steps), "-")
    answered = set()
    for name, asked in steps:
        if name == "Tunisia, plain HTTP" and "Tunisia" in answered:
            break
        result = asked()
        if isinstance(result, str):
            cells[name] = "not asked"
            continue
        if result.get("statusCode") is None:
            cells[name] = "no answer"
            continue
        answered.add(name)
        broken = (result.get("tls") or {}).get("error")
        cells[name] = f"{result['statusCode']}" + (f", certificate: {broken}" if broken else "")
        if result["statusCode"] == 200 and closes_the_site(result.get("rawBody") or ""):
            return [host, "closed by its robots file", *cells.values()]
    return [host, outcome_of(answered, cells), *cells.values()]


def outcome_of(answered, cells):
    """One of the outcomes the runbook explains."""
    abroad = {"here", "France"} & answered
    if "Tunisia" in answered:
        return "answers everywhere" if abroad else "inside Tunisia only"
    if "Tunisia, plain HTTP" in answered:
        return "plain HTTP only"
    if "not asked" in cells.values():
        return "not asked"
    return "abroad only" if abroad else "nowhere today"


def ladder(hosts):
    now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    print(f"# {now}; this machine, and Globalping probes in France and Tunisia; GET /robots.txt only")
    print("host\toutcome\there\tFrance\tTunisia\tTunisia, plain HTTP")
    # A silent host costs four timeouts of some 20 seconds, so many hosts are climbed at once.
    with concurrent.futures.ThreadPoolExecutor(16) as pool:
        for row in pool.map(climb, hosts):
            print("\t".join(row), flush=True)
    return 0


def check():
    """The ladder on recorded answers, without a request. Raises when an outcome is wrong."""
    yes, no = {"statusCode": 200, "rawBody": "User-agent: *\nDisallow: /api/"}, {"statusCode": None}
    shut = {"statusCode": 200, "rawBody": "User-agent: *\nDisallow: /"}
    expired = {"statusCode": 404, "tls": {"error": "CERT_HAS_EXPIRED"}}
    cases = [  # here, France, Tunisia, Tunisia without TLS, the outcome, how many were asked
        (yes, yes, yes, None, "answers everywhere", 3),
        (no, no, expired, None, "inside Tunisia only", 3),
        (no, no, no, yes, "plain HTTP only", 4),
        (no, yes, no, no, "abroad only", 4),
        (no, no, no, no, "nowhere today", 4),
        (shut, yes, yes, None, "closed by its robots file", 1),
        (no, shut, yes, None, "closed by its robots file", 2),
        (no, no, "not asked: 429", "not asked: 429", "not asked", 4),
    ]
    for here, france, tunisia, plain, expected, asked in cases:
        sent = []

        def answer(url, place="here", answers=(here, france, tunisia, plain), sent=sent):
            sent.append(url)
            assert url.endswith("/robots.txt"), f"a step asked for {url}"
            at = 0 if place == "here" else 1 if place == "FR" else 2 if url.startswith("https") else 3
            return answers[at] if place == "here" else ("2027-01-01", answers[at])

        row = climb("site.example", lambda _: True, answer, answer)
        assert row[1] == expected, f"{row} where `{expected}` was expected"
        assert len(sent) == asked, f"{expected}: {len(sent)} requests where {asked} were expected"
    assert climb("site.example", lambda _: False)[1] == "no such name"
    several = "User-agent: GPTBot\nUser-agent: *\nDisallow: /\n"
    assert closes_the_site(several), "two names over one rule are one group"
    assert not closes_the_site("User-agent: GPTBot\nDisallow: /\n\nUser-agent: *\nDisallow: /api/")
    assert not closes_the_site("User-agent: *\nDisallow:\n"), "an empty rule closes nothing"
    print("The ladder holds on its recorded answers.")
    return 0


def main(urls):
    pairs = [(url, country) for url in urls for country in COUNTRIES]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        answers = dict(zip(pairs, pool.map(lambda pair: ask(*pair), pairs)))
    print("| Address | Asked at (UTC) | In Tunisia | In France |\n|---|---|---|---|")
    for url in urls:
        (at, tunisia), (_, france) = (answers[url, country] for country in COUNTRIES)
        print(f"| `{url}` | {(at or '')[:16].replace('T', ' ')} | {tunisia} | {france} |")
    return 0 if all(at for at, _ in answers.values()) else 1


if __name__ == "__main__":
    if sys.argv[1:] == ["--check"]:
        sys.exit(check())
    if sys.argv[1:2] == ["--ladder"]:
        sys.exit(ladder(sys.argv[2:] or READ_BY_THE_PROGRAMS + SILENT_SO_FAR))
    sys.exit(main(sys.argv[1:] or SOURCES))

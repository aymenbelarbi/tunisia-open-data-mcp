#!/usr/bin/env python3
"""Which sources answer in Tunisia, and which answer abroad?

  python3 scripts/probe-from-tunisia.py            prints a Markdown table; changes nothing
  python3 scripts/probe-from-tunisia.py URL ...    the same for these addresses

Several Tunisian sites answer a network in Tunisia and not one abroad. This project is developed
abroad, so a site that gives it no answer may be working. This script asks Globalping
(https://globalping.io), a public measurement network, to send one GET to each address from its
probe in Tunisia and one from France. docs/07-reference/REVERIFY-2027-01-01.md quotes its output.

Globalping needs no account for up to 250 requests an hour. It sends GET, not POST, and returns at
most the first 10,000 characters, so it shows whether a site answers and is no way to read one.
Everything asked through it can be seen by others: pass public addresses only.

Exits 0 when every address was asked, whatever it answered, and 1 otherwise.
"""
import concurrent.futures
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.globalping.io/v1/measurements"
HEADERS = {"Content-Type": "application/json", "User-Agent": "tunisia-open-data-mcp/probe"}
COUNTRIES = ("TN", "FR")
SOURCES = [
    "https://catalog.data.gov.tn/api/3/action/package_search?rows=0",
    "https://catalog.agridata.tn/api/3/action/package_search?rows=0",
    "https://catalogue-data.transport.tn/api/3/action/package_search?rows=0",
    "http://www.openculture.gov.tn/api/3/action/package_search?rows=0",
    "http://dataportal.ins.tn/",
    "https://www.environnement.gov.tn/open-data",
    "https://opendata.interieur.gov.tn/",
    "https://www.finances.gov.tn/fr",
    "https://www.energiemines.gov.tn/fr/tc/publications/",
    "https://www.onagri.nat.tn/Marche-de-gros-bir-el-kasaa/fr/62",
]


def call(url, body=None):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(url, data, HEADERS)
    with urllib.request.urlopen(request, timeout=30) as answer:
        return json.load(answer)


def ask(url, country):
    """What one address answered a probe in one country."""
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
        result = measured["results"][0]["result"]
    except urllib.error.HTTPError as error:
        return None, f"not asked: {error.code} {error.read()[:120].decode(errors='replace')}"
    except (OSError, KeyError, IndexError, ValueError) as error:
        return None, f"not asked: {error}"
    if result.get("statusCode") is None:
        return measured["createdAt"], "no answer: " + " ".join(result.get("rawOutput", "").split())[:90]
    certificate = (result.get("tls") or {}).get("error")
    note = f", certificate: {certificate}" if certificate else ""
    return measured["createdAt"], f"{result['statusCode']}{note}"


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
    sys.exit(main(sys.argv[1:] or SOURCES))

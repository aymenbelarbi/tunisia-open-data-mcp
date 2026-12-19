#!/usr/bin/env bash
# Survey a CKAN portal's DataStore schemas over curl.
#
#   ./scripts/survey-portal.sh agridata  > fixtures/ckan/agridata_datastore_schemas.json
#   ./scripts/survey-portal.sh transport > fixtures/ckan/transport_datastore_schemas.json
#
# WHY THIS EXISTS ALONGSIDE THE RUST SURVEY
#
# `crates/tn-ckan-server/tests/agridata_survey.rs` is the authoritative version
# and does the same job through the real client. Prefer it.
#
# This script exists because the client cannot always reach the portal while
# curl can. An intercepting TLS proxy whose CA carries name constraints that do
# not cover `*.agridata.tn` is refused by rustls and accepted by OpenSSL — see
# `docs/06-runbooks/troubleshooting.md` § NameConstraintViolation. In that
# situation the schemas are still knowable, and knowing them is what stops a
# resource map being written from guesses.
#
# A survey run this way is weaker evidence: the bytes arrived over a chain this
# machine did not authenticate end to end. It is good enough to *design* from —
# the schemas are self-consistent and the data is public — and not good enough
# to be the last word. Regenerate with the Rust test on a clean network.
#
# Writes JSON on stdout, progress on stderr.

set -euo pipefail

command -v python3 >/dev/null || { echo "python3 required" >&2; exit 1; }

PORTAL="${1:?usage: survey-portal.sh <agridata|transport>}"
export PORTAL

python3 <<'PYEOF'
import collections
import datetime
import json
import subprocess
import sys

import os

# Per portal: the base, and the terms reconnaissance confirmed return results.
# `station-climatique` is listed separately on purpose: it is agridata's climate
# corpus, and the question the survey answers is whether that corpus is uniform
# when the rest of the portal is not.
PORTALS = {
    "agridata": (
        "https://catalog.agridata.tn/api/3/action",
        ["name:station-climatique*", "climat", "pluviometrie", "barrage", "eau"],
    ),
    "transport": (
        "https://catalogue-data.transport.tn/api/3/action",
        ["arrets", "stations", "gtfs", "taxis", ""],
    ),
}

PORTAL = os.environ["PORTAL"]
if PORTAL not in PORTALS:
    raise SystemExit("unknown portal: " + PORTAL + "; expected one of " + ", ".join(PORTALS))
BASE, TERMS = PORTALS[PORTAL]


def get(path):
    out = subprocess.run(
        ["curl", "-sS", "--max-time", "60", BASE + path],
        capture_output=True,
        text=True,
    )
    try:
        return json.loads(out.stdout)["result"]
    except Exception:
        return None


surveyed, seen = [], set()

for term in TERMS:
    query = term.replace(":", "%3A").replace(" ", "+")
    found = get("/package_search?q=" + query + "&rows=100")
    if not found:
        print("q=" + term + ": FAILED", file=sys.stderr)
        continue
    print("q=" + term + ": " + str(found["count"]) + " datasets", file=sys.stderr)

    for pkg in found["results"]:
        for res in pkg["resources"]:
            rid = res["id"]
            if not res.get("datastore_active") or rid in seen:
                continue
            seen.add(rid)

            # One row is the cheapest way to get both the field list and real
            # values. Asking for zero returns no fields on this CKAN version,
            # which would look exactly like a vanished resource.
            page = get("/datastore_search?resource_id=" + rid + "&limit=1")
            if not page:
                print("  " + rid + ": schema fetch failed", file=sys.stderr)
                continue

            surveyed.append({
                "dataset": pkg["name"],
                "dataset_title": pkg.get("title"),
                "organization": (pkg.get("organization") or {}).get("name"),
                "resource_id": rid,
                "resource_name": res.get("name"),
                "rows": page.get("total"),
                # Same shape as the openculture survey, so one helper reads
                # every fixture. Verbatim and in portal order: a field id in
                # this family has contained a stray space, and another consumed
                # a whole header row.
                "fields": [{"id": f["id"], "type": f["type"]} for f in page["fields"]],
                "sample": page["records"][0] if page.get("records") else None,
            })

shapes = collections.Counter(
    ",".join(f["id"] for f in entry["fields"] if f["id"] != "_id")
    for entry in surveyed
    if entry["fields"]
)

print(
    "\n" + str(len(surveyed)) + " queryable resources, "
    + str(len(shapes)) + " distinct schemas",
    file=sys.stderr,
)
for shape, count in shapes.most_common(6):
    print("  " + str(count).rjust(4) + " x  " + shape, file=sys.stderr)

json.dump(
    {
        "portal": PORTAL,
        # The day this run was made, in UTC: a fixed date here would stamp every later
        # survey with the day the script was written.
        "surveyed": datetime.datetime.now(datetime.timezone.utc).date().isoformat(),
        "gathered_by": "scripts/survey-portal.sh (curl)",
        "provenance_caveat": (
            "Fetched through an intercepting TLS proxy: the chain was not "
            "authenticated end to end by this machine. Good enough to design a "
            "schema map from, not the last word. Regenerate with `cargo test -p "
            "tn-ckan-server --features live-tests --test agridata_survey -- "
            "--ignored` on a network without interception."
        ),
        "resource_count": len(surveyed),
        "distinct_schemas": len(shapes),
        "resources": surveyed,
    },
    sys.stdout,
    indent=2,
    ensure_ascii=False,
)
PYEOF

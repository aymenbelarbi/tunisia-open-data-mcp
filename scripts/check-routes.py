#!/usr/bin/env python3
"""Ask every program for something a Tunisian site holds, and say which way the answer came (#702).

    cargo build --release --locked
    python3 scripts/check-routes.py target/release > here.tsv
    python3 scripts/check-routes.py --compare tunis.tsv here.tsv

The first form starts each program over stdio, as an assistant does, and makes one call. The
environment is passed on, so `TN_RELAY_URL` and its token decide whether a relay may be used. It
prints one line for each call, its columns divided by tabs: the program, the call, the route
(`direct`, `relay`, `copy`, or the kind of error), the seconds, and a checksum of the answer's
data without the times of reading. A route of `-` means that no relay is set and the site
answered, or that the call asks no site.

The second form compares two such files, from two places. Where both have an answer and the
checksums differ it says so and ends with exit code 1. A site that changed between the two runs
differs too, so make them in the same hour.

It asks each site once or a few times and is not part of any gate.
"""

import concurrent.futures
import hashlib
import json
import pathlib
import subprocess
import sys
import threading
import time

CALLS = [
    ("tn-opendata-mcp", "list_organizations", {"portal": "data-gov-tn"}),
    ("tn-datagovtn-mcp", "list_organizations", {}),
    ("tn-agridata-mcp", "list_organizations", {}),
    ("tn-transport-mcp", "list_organizations", {}),
    ("tn-openculture-mcp", "list_organizations", {}),
    ("tn-ins-mcp", "list_ins_cubes", {}),
    ("tn-environnement-mcp", "list_environment_inventories", {}),
    ("tn-interieur-mcp", "get_administrative_divisions", {}),
    ("tn-publications-mcp", "list_publication_issues", {"publication": "finances/monthly-budget"}),
    ("tn-publications-mcp", "list_publication_issues", {"publication": "energiemines/monthly-report"}),
    ("tn-publications-mcp", "list_publication_issues", {"publication": "ins/census-2024"}),
    ("tn-publications-mcp", "list_publication_issues", {"publication": "onagri/wholesale-prices"}),
    ("tn-publications-mcp", "search_public_procurement", {"publication": "marchespublics/tenders", "limit": 3}),
    ("tn-geo-mcp", "find_geographic_features", {"category": "school", "within": "Tozeur"}),
    ("tn-geo-mcp", "find_administrative_areas", {"query": "Tozeur"}),
]
# A call may wait ten minutes inside a program. This check gives up sooner.
LONGEST_CALL = 300


def ask(folder, program, tool, arguments):
    """One call in a program of its own. Returns the route or the error, and the checksum."""
    process = subprocess.Popen(
        [str(folder / program)],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
    )
    hello = {
        "protocolVersion": "2025-11-25",
        "capabilities": {},
        "clientInfo": {"name": "check-routes", "version": "1"},
    }
    messages = [
        {"id": 1, "method": "initialize", "params": hello},
        {"method": "notifications/initialized"},
        {"id": 2, "method": "tools/call", "params": {"name": tool, "arguments": arguments}},
    ]
    limit = threading.Timer(LONGEST_CALL, process.kill)
    limit.start()
    try:
        for message in messages:
            process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        process.stdin.flush()
        for line in process.stdout:
            answer = json.loads(line)
            if answer.get("id") == 2 and "method" not in answer:
                return read(answer)
        return "no_answer", "-"
    finally:
        limit.cancel()
        process.kill()
        process.wait()


def without_times(value):
    """The same value without the fields that say when a source was read."""
    if isinstance(value, dict):
        return {k: without_times(v) for k, v in value.items() if k != "retrieved_at"}
    if isinstance(value, list):
        return [without_times(item) for item in value]
    return value


def read(answer):
    result = answer.get("result")
    if result is None:
        return "protocol_error", "-"
    content = result.get("structuredContent")
    if result.get("isError") or content is None:
        try:
            return json.loads(result["content"][0]["text"])["error"], "-"
        except (KeyError, IndexError, ValueError):
            return "tool_error", "-"
    data = json.dumps(without_times(content.get("data")), ensure_ascii=False, sort_keys=True)
    return content["source"].get("route", "-"), hashlib.sha256(data.encode()).hexdigest()[:16]


def row(folder, call):
    program, tool, arguments = call
    started = time.monotonic()
    route, checksum = ask(folder, program, tool, arguments)
    asked = f"{tool} {json.dumps(arguments, ensure_ascii=False)}" if arguments else tool
    return "\t".join([program, asked, route, f"{time.monotonic() - started:.1f}", checksum])


def rows_of(path):
    lines = pathlib.Path(path).read_text(encoding="utf-8").splitlines()
    table = [line.split("\t") for line in lines if line and not line.startswith("#")]
    return {(line[0], line[1]): (line[2], line[4]) for line in table}


def compare(one, other):
    first, second = rows_of(one), rows_of(other)
    if first.keys() != second.keys():
        sys.exit("the two files hold different calls: make both with the same version of this script")
    different = 0
    for call, (route, checksum) in first.items():
        other_route, other_checksum = second[call]
        if "-" in (checksum, other_checksum):
            verdict = "one has no answer" if checksum != other_checksum else "neither has an answer"
        elif checksum == other_checksum:
            verdict = "same data"
        else:
            verdict, different = "DIFFERENT DATA", different + 1
        print("\t".join([*call, route, other_route, verdict]))
    return different


def main():
    arguments = sys.argv[1:]
    if len(arguments) == 3 and arguments[0] == "--compare":
        sys.exit(1 if compare(arguments[1], arguments[2]) else 0)
    if len(arguments) != 1 or not pathlib.Path(arguments[0]).is_dir():
        sys.exit(__doc__)
    folder = pathlib.Path(arguments[0]).resolve()
    print(f"# {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}")
    print("# program\tcall\troute\tseconds\tchecksum of the data")
    with concurrent.futures.ThreadPoolExecutor(4) as several:
        for line in several.map(lambda call: row(folder, call), CALLS):
            print(line, flush=True)


if __name__ == "__main__":
    main()

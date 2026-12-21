#!/usr/bin/env python3
"""compare_runs.py RUN1/results.json RUN2/results.json

Prints Markdown tables with the main figure of each measure in two separate
invocations and the difference between them, so run-to-run variation is visible.
Standard library only."""
import json
import sys


def pct(a, b):
    return "n/a" if not a or b is None else "%+.1f%%" % ((b - a) / a * 100.0)


def main():
    r1, r2 = (json.load(open(p)) for p in sys.argv[1:3])
    import os
    l1, l2 = (os.path.basename(os.path.dirname(os.path.abspath(p))) for p in sys.argv[1:3])
    names = [n for n in r1["stdio"] if n in r2["stdio"]]
    print("### stdio, %s vs %s (columns 1 / 2)\n" % (l1, l2))
    print("| subject | cold median ms (1 / 2 / diff) | tools/list median ms (1 / 2 / diff) | list_portals median ms (1 / 2 / diff) | RSS after loops kB (1 / 2) | seq tools/list calls/s (1 / 2 / diff) |\n|---|---|---|---|---|---|")
    for n in names:
        a, b = r1["stdio"][n], r2["stdio"][n]
        cs = (a["cold_start"]["median_ms"], b["cold_start"]["median_ms"])
        ts = (a["tools_list"]["median_ms"], b["tools_list"]["median_ms"])
        lp = (a.get("list_portals", {}).get("median_ms"), b.get("list_portals", {}).get("median_ms"))
        sq = (a["seq_tools_list"]["calls_per_s"], b["seq_tools_list"]["calls_per_s"])
        print("| %s | %.2f / %.2f / %s | %.3f / %.3f / %s | %s | %d / %d | %.0f / %.0f / %s |" % (
            n, cs[0], cs[1], pct(*cs), ts[0], ts[1], pct(*ts),
            "n/a" if lp[0] is None else "%.3f / %.3f / %s" % (lp[0], lp[1], pct(*lp)),
            a["mem_after_loops"]["VmRSS"], b["mem_after_loops"]["VmRSS"], sq[0], sq[1], pct(*sq)))
    print("\n### HTTP requests per second, %s vs %s (columns 1 / 2)\n" % (l1, l2))
    print("| subject | request | conns | req/s (1) | req/s (2) | diff | p99 ms (1) | p99 ms (2) | generator-bound 1 / 2 |\n|---|---|---|---|---|---|---|---|---|")
    by2 = {e["key"]: e for e in r2["http"]["subjects"]}
    for e1 in r1["http"]["subjects"]:
        e2 = by2.get(e1["key"])
        if e2 is None:
            continue
        for kind in e1["kinds"]:
            if kind not in e2["kinds"]:
                continue
            for x, y in zip(e1["kinds"][kind]["runs"], e2["kinds"][kind]["runs"]):
                print("| %s | %s | %d | %s | %s | %s | %.2f | %.2f | %s / %s |" % (
                    e1["key"], kind, x["conns"], x["rps"], y["rps"], pct(x["rps"], y["rps"]), x["p99_ms"], y["p99_ms"],
                    x["generator_bound"], y["generator_bound"]))


if __name__ == "__main__":
    main()

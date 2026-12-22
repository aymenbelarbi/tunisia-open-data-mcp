#!/usr/bin/env python3
"""outside.py: the stdio measures of bench.py, taken for the eight tn-*-mcp programs
and for the reference servers the protocol's maintainers publish.

bench.py compares the programs with a reference server that serves the same tool
list.  That reference was written here.  This script takes the same stdio measures
for the reference servers the protocol's maintainers publish.  Each serves its own
tools, so the work behind a call differs; the report says so beside every figure.

Standard library only.  Every start of a subject happens inside `unshare -rn`
(a network namespace with no outside network), as in bench.py.

`--streams pipes` (the default) hands each subject pipes, as a shell and most
launchers do.  `--streams sockets` hands it Unix stream sockets, as a client built
on Node does.  A server may read the two differently, so both are worth a run.

  run      measure every subject, write results.json
  report   results.json -> report.md

Measures (as bench.py: perf_counter_ns from the write of a request to the read
of its complete response; cold start includes the process spawn)
  a  cold start: spawn -> complete answer to `initialize`, interleaved over subjects
  b  VmRSS / VmHWM of the server process after initialize + tools/list, and after the loops
  c  tools/list round trip, warm calls discarded
  d  the subject's cheapest tool call, warm calls discarded
  e  sequential calls per second over a fixed window, for c and for d
  f  `ping` round trip: the same work for every subject, so the one like-for-like figure

The subjects file is JSON: a list of
  {"name": "...", "argv": ["/abs/program", "arg"], "env": {}, "package": "name version",
   "tool": {"name": "echo", "arguments": {"message": "x"}}}
`tool` is the cheapest call the subject offers; leave it out to skip measure d.
"""

import argparse
import importlib.util
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))


def load_bench():
    spec = importlib.util.spec_from_file_location("bench", os.path.join(HERE, "bench.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


B = load_bench()
ns = time.perf_counter_ns


def tool_request(tool):
    return lambda i: B.req_bytes(i, "tools/call", {"name": tool["name"], "arguments": tool.get("arguments", {})})


def session(subject, tool, home, n_warm, n_meas, window_s):
    """One persistent process: memory, tools/list, the cheapest tool call, sequential rates."""
    p = B.spawn_stdio(subject, home)
    try:
        pipe, init_line = B.handshake(p)
        pid = B.server_pid(p)
        tl_req = B.req_bytes(2, "tools/list")
        _, tl_line = pipe.call(2, tl_req)
        _, tl_line = pipe.call(2, tl_req)
        tools = json.loads(tl_line)["result"]["tools"]
        init = json.loads(init_line)["result"]
        res = {"subject": subject.name, "exe": os.readlink("/proc/%d/exe" % pid),
               "negotiated_protocol": init.get("protocolVersion"),
               "server_info": init.get("serverInfo"),
               "n_tools": len(tools), "tools_list_bytes": len(tl_line),
               "mem_after_init_tools_list": B.proc_status(pid)}
        rid = 100

        def loop(make):
            nonlocal rid
            reqs = [(rid + i, make(rid + i)) for i in range(n_warm + n_meas)]
            rid += n_warm + n_meas
            lat, sizes, errors = [], set(), 0
            for i, (r, data) in enumerate(reqs):
                dt, line = pipe.call(r, data)
                if i >= n_warm:
                    lat.append(dt)
                    sizes.add(len(line))
                    errors += (b'"error"' in line[:80]) or (b'"isError":true' in line)
            out = B.summarize_ms(lat)
            out["response_bytes"] = sorted(sizes)
            out["errors"] = errors
            return out

        def window(make):
            nonlocal rid
            count, start = 0, ns()
            end = start + int(window_s * 1e9)
            while True:
                rid += 1
                pipe.call(rid, make(rid))
                count += 1
                if ns() >= end:
                    break
            el = (ns() - start) / 1e9
            return {"calls": count, "seconds": round(el, 3), "calls_per_s": round(count / el, 1)}

        res["ping"] = loop(lambda i: B.req_bytes(i, "ping"))
        res["seq_ping"] = window(lambda i: B.req_bytes(i, "ping"))
        res["tools_list"] = loop(lambda i: B.req_bytes(i, "tools/list"))
        res["seq_tools_list"] = window(lambda i: B.req_bytes(i, "tools/list"))
        if tool:
            make = tool_request(tool)
            res["tool_name"] = tool["name"]
            if tool["name"] == "list_portals":
                # list_portals answers from live portal state; wait, untimed, for the offline state to settle
                res["settle_wait_s"] = B.wait_settled(pipe, 500, make)
                rid = 1000
            _, first = pipe.call(rid, make(rid))
            rid += 1
            first_result = json.loads(first)
            res["tool_first_call_is_error"] = "error" in first_result or bool(first_result.get("result", {}).get("isError"))
            res["tool_call"] = loop(make)
            res["seq_tool_call"] = window(make)
        res["mem_after_loops"] = B.proc_status(pid)
        return res
    finally:
        B.stop(p)


def do_run(a):
    log = lambda m: print(m, file=sys.stderr, flush=True)
    os.makedirs(a.out, exist_ok=True)
    home = os.path.join(a.out, "home")
    os.makedirs(home, exist_ok=True)
    n_cold, n_warm, n_meas, window_s = (3, 5, 20, 0.5) if a.quick else (30, 50, 500, 3.0)
    B.STREAMS = a.streams
    spec = json.load(open(a.subjects, encoding="utf-8"))
    subjects, tools, packages, kind = [], {}, {}, {}
    for name in B.PROGRAMS:
        s = B.Subject(name, [os.path.join(a.programs, name)])
        subjects.append(s)
        tools[name] = {"name": "list_portals", "arguments": {}}
        kind[name] = "program"
    for entry in spec:
        s = B.Subject(entry["name"], entry["argv"], entry.get("env"))
        subjects.append(s)
        tools[s.name] = entry.get("tool")
        packages[s.name] = entry.get("package")
        kind[s.name] = "outside"
    res = {"machine": B.machine_info(), "started_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "counts": {"cold": n_cold, "warm": n_warm, "measured": n_meas, "window_s": window_s},
           "program_versions": B.program_versions(a.programs, home), "packages": packages, "kind": kind,
           "loadavg_start": os.getloadavg(), "streams": a.streams, "subjects": {}}
    for s in subjects:                       # unmeasured start of each subject first (page cache, bytecode)
        B.cold_start_once(s, home)
    cold = {s.name: [] for s in subjects}
    fails = {s.name: 0 for s in subjects}
    for r in range(n_cold):                  # interleaved, so a slow phase of the machine hits everyone alike
        order = subjects[r % len(subjects):] + subjects[:r % len(subjects)]
        for s in order:
            dt, ok = B.cold_start_once(s, home)
            cold[s.name].append(dt)
            fails[s.name] += (not ok)
    for s in subjects:
        c = B.summarize_ms(cold[s.name])
        c["failed_initialize"] = fails[s.name]
        res["subjects"][s.name] = {"cold_start": c}
        log("cold    %-44s median %8.2f ms  p95 %8.2f" % (s.name, c["median_ms"], c["p95_ms"]))
    for s in subjects:
        tool = tools[s.name]
        if kind[s.name] == "program":        # a program without list_portals has no cheapest call named here
            probe = B.spawn_stdio(s, home)
            try:
                pipe, _ = B.handshake(probe)
                _, line = pipe.call(2, B.req_bytes(2, "tools/list"))
                if "list_portals" not in B.tool_names(line):
                    tool = None
            finally:
                B.stop(probe)
        r = session(s, tool, home, n_warm, n_meas, window_s)
        res["subjects"][s.name].update(r)
        log("session %-44s tools/list median %7.3f ms  rss %s kB" % (
            s.name, r["tools_list"]["median_ms"], r["mem_after_loops"].get("VmRSS")))
    res["loadavg_end"] = os.getloadavg()
    res["finished_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    with open(os.path.join(a.out, "results.json"), "w", encoding="utf-8") as fh:
        json.dump(res, fh, indent=1)
    log("wrote %s" % os.path.join(a.out, "results.json"))


def do_report(a):
    res = json.load(open(os.path.join(a.out, "results.json"), encoding="utf-8"))
    c = res["counts"]
    out = ["# Programs beside the protocol's reference servers (stdio)", "",
           "Started %s, finished %s. %d cold starts, %d warm and %d measured calls per loop, %.1f s windows." % (
               res["started_utc"], res["finished_utc"], c["cold"], c["warm"], c["measured"], c["window_s"]),
           "Each subject was handed %s as its standard input and output." % res.get("streams", "pipes"), "",
           "| Subject | Cold start, median ms | RSS after loops, kB | `ping`, median ms | p99 ms | pings/s | Tools | "
           "`tools/list` bytes | `tools/list`, median ms | p99 ms | Cheapest call | answer bytes | median ms | p99 ms | calls/s |",
           "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for name, r in res["subjects"].items():
        tc, seq = r.get("tool_call"), r.get("seq_tool_call")
        out.append("| %s | %.2f | %s | %.3f | %.3f | %.0f | %d | %d | %.3f | %.3f | %s | %s | %s | %s | %s |" % (
            name, r["cold_start"]["median_ms"], r["mem_after_loops"].get("VmRSS"),
            r["ping"]["median_ms"], r["ping"]["p99_ms"], r["seq_ping"]["calls_per_s"],
            r["n_tools"], r["tools_list_bytes"], r["tools_list"]["median_ms"], r["tools_list"]["p99_ms"],
            "`%s`" % r["tool_name"] if tc else "none",
            "/".join(str(b) for b in tc["response_bytes"]) if tc else "",
            "%.3f" % tc["median_ms"] if tc else "", "%.3f" % tc["p99_ms"] if tc else "",
            "%.0f" % seq["calls_per_s"] if seq else ""))
    out += ["", "`ping` is the same work for every subject. Each subject serves its own tools, so a `tools/list`",
            "answer and a cheapest call are different work from one subject to the next; the bytes columns say",
            "how much each answer carries.", ""]
    with open(os.path.join(a.out, "report.md"), "w", encoding="utf-8") as fh:
        fh.write("\n".join(out))
    print("\n".join(out))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("run")
    p.add_argument("--programs", default="target/x86_64-unknown-linux-musl/release", help="directory holding the tn-*-mcp programs")
    p.add_argument("--subjects", required=True, help="JSON file listing the outside servers")
    p.add_argument("--out", default="bench-outside", help="output directory")
    p.add_argument("--quick", action="store_true", help="smoke test: tiny counts")
    p.add_argument("--streams", choices=["pipes", "sockets"], default="pipes",
                   help="what each subject is handed as standard input and output")
    p.set_defaults(func=do_run)
    p = sub.add_parser("report")
    p.add_argument("--out", default="bench-outside")
    p.set_defaults(func=do_report)
    a = ap.parse_args()
    a.func(a)


if __name__ == "__main__":
    main()

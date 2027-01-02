#!/usr/bin/env python3
"""bench.py: same-machine comparison of the eight tn-*-mcp programs with a
reference server built on the official Python SDK (reference_server.py).

Standard library only, so the driver costs the same for every subject.
Everything runs offline: every start of a subject happens inside a network
namespace with no outside network (`unshare -rn`).

Sub-commands (run.sh calls `all` and then `report`):

  capture   start one program over stdio and write capture.json: its
            initialize, tools/list and list_portals answers.  The reference
            serves exactly those.
  stdio     the stdio suite, every subject (see "Measures" below)
  http      the HTTP suite, run inside ONE `unshare -rn` namespace
  all       capture + stdio + http, writes results.json
  report    results.json -> report.md

Measures (timing is time.perf_counter_ns, from the write of a request to the
read of its complete response; cold start includes the process spawn)
  stdio  a  cold start: spawn -> complete answer to `initialize`
         b  VmRSS / VmHWM of the SERVER pid after initialize + one tools/list,
            and again after the call loops
         c  tools/list round trip, WARM calls discarded, N calls measured
         d  list_portals round trip, same counts (subjects that have it)
         e  sequential calls per second over a fixed window
  http   tools/list and list_portals over keep-alive connections at 1, 8 and
         32 parallel connections: requests/s, p50/p95/p99, errors, server RSS.
         A raw-socket generator (prebuilt request bytes, several generator
         processes) is CALIBRATED against a trivial raw-socket responder.
"""

import argparse
import array
import base64
import json
import math
import os
import select
import socket
import statistics
import struct
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REFERENCE_PY = os.path.join(HERE, "reference_server.py")
PROGRAMS = [
    "tn-agridata-mcp", "tn-datagovtn-mcp", "tn-environnement-mcp", "tn-geo-mcp",
    "tn-ins-mcp", "tn-interieur-mcp", "tn-openculture-mcp", "tn-opendata-mcp",
    "tn-publications-mcp", "tn-transport-mcp",
]
REF = "reference-python-sdk"
PAYLOAD = {}     # subject name -> {"tools_list": line, "list_portals": line}, written out by do_all
CAPTURE_PROGRAM = "tn-opendata-mcp"
ns = time.perf_counter_ns

INIT = b'{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"bench","version":"1"}}}\n'
INITIALIZED = b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n'
PROTO = "2025-11-25"   # the handshake revision; HTTP requests use the same method bodies, no initialize (stateless; see ours_env)


def req_bytes(rid, method, params=None):
    """One newline-delimited JSON-RPC request, built before the timer starts."""
    o = {"jsonrpc": "2.0", "id": rid, "method": method}
    if params is not None:
        o["params"] = params
    return json.dumps(o, separators=(",", ":")).encode() + b"\n"


# --------------------------------------------------------------------------
# statistics
# --------------------------------------------------------------------------
def pct(sorted_vals, q):
    """Nearest-rank percentile of an ascending list; q in (0,1]."""
    if not sorted_vals:
        return None
    k = max(1, math.ceil(q * len(sorted_vals)))
    return sorted_vals[k - 1]


def summarize_ms(samples_ns):
    """median/p95/p99/min/max/mean in milliseconds from nanosecond samples."""
    s = sorted(samples_ns)
    ms = lambda v: None if v is None else round(v / 1e6, 4)
    return {
        "n": len(s), "median_ms": ms(statistics.median(s)) if s else None,
        "p95_ms": ms(pct(s, 0.95)), "p99_ms": ms(pct(s, 0.99)),
        "min_ms": ms(s[0] if s else None), "max_ms": ms(s[-1] if s else None),
        "mean_ms": ms(statistics.fmean(s)) if s else None,
    }


# --------------------------------------------------------------------------
# machine facts
# --------------------------------------------------------------------------
def machine_info():
    cpu = ""
    with open("/proc/cpuinfo") as fh:
        for line in fh:
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    mem = ""
    with open("/proc/meminfo") as fh:
        mem = fh.readline().split(":", 1)[1].strip()
    try:
        import importlib.metadata as md
        mcp_v = md.version("mcp")
    except Exception:
        mcp_v = "unknown"
    return {
        "nproc": os.cpu_count(), "cpu_model": cpu, "mem_total": mem,
        "kernel": os.uname().release, "python": sys.version.split()[0], "mcp_sdk": mcp_v,
        "loadavg": os.getloadavg(), "date_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }


def proc_status(pid):
    """VmRSS and VmHWM (kB) of a pid, and Pss (proportional set size: shared pages, such as the
    system Python's own libraries, are divided by the processes sharing them) from smaps_rollup."""
    out = {}
    with open("/proc/%d/status" % pid) as fh:
        for line in fh:
            if line.startswith(("VmRSS:", "VmHWM:")):
                out[line.split(":")[0]] = int(line.split()[1])
    try:
        with open("/proc/%d/smaps_rollup" % pid) as fh:
            for line in fh:
                if line.startswith(("Pss:", "Pss_Anon:", "Pss_File:")):
                    out[line.split(":")[0]] = int(line.split()[1])
    except OSError:
        pass
    return out


def cpu_ticks(pid):
    """utime+stime (clock ticks) of a process, all threads."""
    with open("/proc/%d/stat" % pid) as fh:
        f = fh.read().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])


TCK = os.sysconf("SC_CLK_TCK")


def clean_env(home, extra=None):
    """A minimal environment: no proxy variables, no TN_* unless asked."""
    env = {"PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": home, "LANG": "C.UTF-8"}
    if extra:
        env.update(extra)
    return env


# --------------------------------------------------------------------------
# stdio subject
# --------------------------------------------------------------------------
class Subject:
    """A server to be started over stdio (always inside `unshare -rn`)."""

    def __init__(self, name, argv, env=None):
        self.name, self.argv, self.env = name, argv, env or {}


# What a subject is handed as standard input and output: "pipes" or "sockets".  A shell and
# most launchers hand a program pipes; a client built on Node hands it Unix stream sockets.
STREAMS = "pipes"


def spawn_stdio(subject, home):
    # Many calls must be served: the stdio call rate is set out of the way (#530).
    # And every line read is taken for an answer: the program sends no ping (#537).
    harness = {"TN_MCP_STDIO_CALL_RPS": "1000000", "TN_MCP_STDIO_CALL_BURST": "1000000",
               "TN_MCP_PING_INTERVAL_SECS": "0"}
    argv, env = ["unshare", "-rn"] + subject.argv, clean_env(home, dict(harness, **subject.env))
    if STREAMS == "pipes":
        return subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL, env=env, bufsize=0)
    ours_out, theirs_in = socket.socketpair()      # this side writes, the subject reads
    theirs_out, ours_in = socket.socketpair()      # the subject writes, this side reads
    try:
        p = subprocess.Popen(argv, stdin=theirs_in.fileno(), stdout=theirs_out.fileno(),
                             stderr=subprocess.DEVNULL, env=env)
    finally:
        theirs_in.close()
        theirs_out.close()
    p.stdin = os.fdopen(ours_out.detach(), "wb", buffering=0)
    p.stdout = os.fdopen(ours_in.detach(), "rb", buffering=0)
    return p


def server_pid(p):
    """The pid of the real server.  `unshare` execs the program without forking, so the
    Popen pid becomes the server once the exec has happened; wait for that (the exe link
    stops pointing at `unshare`) and fall back to a child if it ever forks."""
    for _ in range(300):
        exe = os.path.basename(os.readlink("/proc/%d/exe" % p.pid))
        if exe != "unshare":
            return p.pid
        time.sleep(0.01)
    with open("/proc/%d/task/%d/children" % (p.pid, p.pid)) as fh:
        kids = fh.read().split()
    if kids:
        return int(kids[0])
    raise RuntimeError("could not find the server pid under unshare")


class Pipe:
    """Line reader over the raw pipe fds; no buffering beyond the line in flight."""

    def __init__(self, p):
        self.w, self.r, self.buf = p.stdin.fileno(), p.stdout.fileno(), b""
        # one buffer for every read: `os.read(fd, 1 << 20)` allocates a megabyte per call, which
        # cost 15 to 95 microseconds per 96 KiB answer in a pipe micro-test, inside the timer
        self.rbuf = bytearray(1 << 20)
        self.rmv = memoryview(self.rbuf)

    def readline(self):
        while True:
            n = os.readv(self.r, [self.rmv])
            chunk = bytes(self.rmv[:n])
            if not chunk:
                raise EOFError("server closed stdout")
            j = chunk.find(b"\n")
            if j >= 0:
                line = self.buf + chunk[:j]
                self.buf = chunk[j + 1:]
                return line
            self.buf += chunk
            # a newline can only be in a later chunk; keep reading

    def read_line_buffered(self):
        # a complete line may already sit in self.buf
        j = self.buf.find(b"\n")
        if j >= 0:
            line, self.buf = self.buf[:j], self.buf[j + 1:]
            return line
        return self.readline()

    def call(self, rid, data):
        """Write one request, read until the response with this id; returns (ns, line)."""
        marker = b'"id":%d,' % rid
        t0 = ns()
        os.write(self.w, data)
        line = self.read_line_buffered()
        t1 = ns()
        while marker not in line[:60]:           # a notification or other id: keep reading
            if json.loads(line).get("id") == rid:
                break
            line = self.read_line_buffered()
            t1 = ns()
        return t1 - t0, line


def handshake(p):
    """initialize + initialized; returns (Pipe, init response line)."""
    pipe = Pipe(p)
    _, line = pipe.call(1, INIT)
    os.write(pipe.w, INITIALIZED)
    return pipe, line


def stop(p):
    try:
        p.stdin.close()
    except Exception:
        pass
    p.kill()
    p.wait()


def cold_start_once(subject, home):
    t0 = ns()
    p = spawn_stdio(subject, home)
    pipe = Pipe(p)
    os.write(pipe.w, INIT)
    line = pipe.read_line_buffered()
    t1 = ns()
    ok = b'"result"' in line[:60]
    stop(p)
    return t1 - t0, ok


def lp_settled(result):
    """list_portals reports live portal state.  Offline, each portal reads `connecting`
    for about ten seconds after start and then `unavailable`; the answer changes size
    when that happens.  True once no portal is `connecting`."""
    try:
        return all(d.get("reachability") != "connecting" for d in result["structuredContent"]["data"])
    except Exception:
        return False


def wait_settled(pipe, rid0, lp_req, max_s=40.0):
    """Poll list_portals once a second (not timed) until it settles; returns seconds waited."""
    t0 = time.time()
    k = 0
    while time.time() - t0 < max_s:
        _, line = pipe.call(rid0 + k, lp_req(rid0 + k))
        k += 1
        if lp_settled(json.loads(line)["result"]):
            return round(time.time() - t0, 1)
        time.sleep(1.0)
    return None


def tool_names(tools_line):
    return [t["name"] for t in json.loads(tools_line)["result"]["tools"]]


def session(subject, home, capture, n_warm, n_meas, window_s):
    """One persistent process: memory, tools/list, list_portals, sequential rate."""
    p = spawn_stdio(subject, home)
    try:
        pipe, init_line = handshake(p)
        pid = server_pid(p)
        exe = os.readlink("/proc/%d/exe" % pid)
        TL = req_bytes(2, "tools/list")
        _, tl_line = pipe.call(2, TL)
        tl = json.loads(tl_line)
        names = [t["name"] for t in tl["result"]["tools"]]
        has_lp = "list_portals" in names
        res = {"subject": subject.name, "pid": pid, "exe": exe, "n_tools": len(names), "has_list_portals": has_lp,
               "init_bytes": len(init_line), "tools_list_bytes": len(tl_line)}
        # verification against the capture (semantic, not byte, equality)
        res["tools_equal_capture"] = tl["result"]["tools"] == capture["tools_list_result"]["tools"]
        res["tools_list_result_keys"] = sorted(tl["result"].keys())
        mem1 = proc_status(pid)
        res["mem_after_init_tools_list"] = mem1
        lp_req = lambda i: req_bytes(i, "tools/call", {"name": "list_portals", "arguments": {}})
        rid = 100

        def loop(make, n_w, n_m):
            """Prebuilt request bytes (built before the timer); the first n_w calls are discarded."""
            nonlocal rid
            reqs = [(rid + i, make(rid + i)) for i in range(n_w + n_m)]
            rid += n_w + n_m
            lat, bytes_seen = [], set()
            for i, (r, data) in enumerate(reqs):
                dt, line = pipe.call(r, data)
                if i >= n_w:
                    lat.append(dt)
                    bytes_seen.add(len(line))
            return lat, sorted(bytes_seen)

        def window(make):
            """Sequential calls per second over a fixed window.  The request bytes are built
            in the loop (a few microseconds, the same for every subject)."""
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

        if has_lp:                                   # one verified call before the loops (not timed into any figure)
            _, lp_line = pipe.call(3, lp_req(3))
            lp = json.loads(lp_line)
            lpr_ = lp.get("result", {})
            res["list_portals_bytes_first_call"] = len(lp_line)
            res["list_portals_is_error"] = bool(lpr_.get("isError")) or "error" in lp
            res["list_portals_same_keys_as_capture"] = (
                sorted(lpr_.keys()) == sorted(capture["list_portals_result"].keys()) and
                sorted(lpr_.get("structuredContent", {}).keys()) == sorted(capture["list_portals_result"]["structuredContent"].keys()))
        # (c) tools/list, (e) sequential tools/list
        lat, bs = loop(lambda i: req_bytes(i, "tools/list"), n_warm, n_meas)
        res["tools_list"] = summarize_ms(lat)
        res["tools_list"]["response_bytes"] = bs
        res["seq_tools_list"] = window(lambda i: req_bytes(i, "tools/list"))
        PAYLOAD[subject.name] = {"tools_list": tl_line}
        if has_lp:
            # list_portals answers from live portal state; wait (untimed) for the offline state to settle
            res["list_portals_settle_wait_s"] = wait_settled(pipe, 500, lp_req)
            rid = 1000
            _, PAYLOAD[subject.name]["list_portals"] = pipe.call(999, lp_req(999))
            lat, bs = loop(lp_req, n_warm, n_meas)
            res["list_portals"] = summarize_ms(lat)
            res["list_portals"]["response_bytes"] = bs
            res["seq_list_portals"] = window(lp_req)
        res["mem_after_loops"] = proc_status(pid)
        return res
    finally:
        stop(p)


def stdio_suite(subjects, home, capture, n_cold, n_warm, n_meas, window_s, log):
    results = {s.name: {} for s in subjects}
    # unmeasured start of each subject first (page cache, bytecode)
    for s in subjects:
        cold_start_once(s, home)
    # (a) cold start, interleaved so slow phases of a shared machine hit everyone alike
    cold = {s.name: [] for s in subjects}
    fails = {s.name: 0 for s in subjects}
    for r in range(n_cold):
        order = subjects[r % len(subjects):] + subjects[:r % len(subjects)]
        for s in order:
            dt, ok = cold_start_once(s, home)
            cold[s.name].append(dt)
            fails[s.name] += (not ok)
    for s in subjects:
        c = summarize_ms(cold[s.name])
        c["failed_initialize"] = fails[s.name]
        results[s.name]["cold_start"] = c
        log("cold %-24s median %.2f ms  p95 %.2f  min %.2f" % (s.name, c["median_ms"], c["p95_ms"], c["min_ms"]))
    # (b)-(e) one persistent process per subject
    for s in subjects:
        la0 = os.getloadavg()[0]
        r = session(s, home, capture, n_warm, n_meas, window_s)
        r["loadavg1_before_after"] = [la0, os.getloadavg()[0]]
        results[s.name].update(r)
        log("session %-24s tools/list median %.3f ms  rss %s kB" % (
            s.name, r["tools_list"]["median_ms"], r["mem_after_loops"].get("VmRSS")))
    return results


# --------------------------------------------------------------------------
# capture
# --------------------------------------------------------------------------
def strip_volatile(r):
    """list_portals minus its two clocks: `source.retrieved_at` (one-second resolution) and each
    portal's `checked_at` (the second its last probe ended); both are also inside the JSON text."""
    import copy, re
    r = copy.deepcopy(r)
    r["structuredContent"]["source"].pop("retrieved_at", None)
    for d in r["structuredContent"].get("data", []):
        d.pop("checked_at", None)
    for c in r.get("content", []):
        if c.get("type") == "text":
            c["text"] = re.sub(r'"retrieved_at":"[^"]*"', '"retrieved_at":""', c["text"])
            c["text"] = re.sub(r'"checked_at":\d+', '"checked_at":0', c["text"])
    return r


def do_capture(programs_dir, home, out_path, log):
    s = Subject(CAPTURE_PROGRAM, [os.path.join(programs_dir, CAPTURE_PROGRAM)])
    p = spawn_stdio(s, home)
    try:
        pipe, init_line = handshake(p)
        _, tl1 = pipe.call(2, req_bytes(2, "tools/list"))
        _, tl2 = pipe.call(3, req_bytes(3, "tools/list"))
        lpr = lambda i: req_bytes(i, "tools/call", {"name": "list_portals", "arguments": {}})
        settle = wait_settled(pipe, 1000, lpr)          # capture the settled (offline) state, not `connecting`
        log("list_portals settled after %s s" % settle)
        _, lp1 = pipe.call(4, lpr(4))
        time.sleep(1.1)                                  # retrieved_at has one-second resolution
        _, lp2 = pipe.call(5, lpr(5))
    finally:
        stop(p)
    cap = {
        "program": CAPTURE_PROGRAM,
        "initialize_result": json.loads(init_line)["result"],
        "tools_list_result": json.loads(tl1)["result"],
        "list_portals_result": json.loads(lp1)["result"],
        "settle_wait_s": settle,
        "stable": {"tools_list": json.loads(tl1)["result"] == json.loads(tl2)["result"],
                   "list_portals_exact": json.loads(lp1)["result"] == json.loads(lp2)["result"],
                   "list_portals_ignoring_retrieved_at": strip_volatile(json.loads(lp1)["result"]) == strip_volatile(json.loads(lp2)["result"])},
    }
    with open(out_path, "w") as fh:
        json.dump(cap, fh)
    log("captured %d tools; stable=%s" % (len(cap["tools_list_result"]["tools"]), cap["stable"]))
    return cap


# --------------------------------------------------------------------------
# HTTP: loopback, generator, responder
# --------------------------------------------------------------------------
def lo_up():
    """Bring `lo` up inside a fresh network namespace (no `ip` needed): SIOCSIFFLAGS."""
    import fcntl
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    ifr = struct.pack("16sH14s", b"lo", 0, b"")
    flags = struct.unpack("16sH14s", fcntl.ioctl(s, 0x8913, ifr))[1]           # SIOCGIFFLAGS
    fcntl.ioctl(s, 0x8914, struct.pack("16sH14s", b"lo", flags | 0x1 | 0x40, b""))  # IFF_UP|IFF_RUNNING
    s.close()


def loopback_check():
    """Listen on 127.0.0.1, connect, round-trip a byte; also prove no outside route."""
    srv = socket.socket()
    srv.bind(("127.0.0.1", 0))
    srv.listen(1)
    c = socket.create_connection(srv.getsockname(), timeout=2)
    a, _ = srv.accept()
    c.sendall(b"x")
    ok = a.recv(1) == b"x"
    for s in (c, a, srv):
        s.close()
    with open("/proc/net/route") as fh:
        routes = len(fh.read().strip().splitlines()) - 1
    return {"loopback_roundtrip": ok, "kernel_routes_in_namespace": routes}


def gen_main(a):
    """Load generator process: epoll over `conns` keep-alive sockets, closed loop."""
    req = open(a.request, "rb").read()
    ep = select.epoll()
    conns = {}
    for _ in range(a.conns):
        s = socket.create_connection((a.host, a.port))
        s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        s.setblocking(False)
        buf = bytearray(1 << 20)
        conns[s.fileno()] = [s, buf, memoryview(buf), 0, 0, False, 0, 0]   # sock, buf, mv, have, total, chunked, status, t_send
        ep.register(s.fileno(), select.EPOLLIN)
    while time.time() < a.start_at:
        time.sleep(0.001)
    t_start = ns()
    m_from = t_start + int(a.warm * 1e9)
    m_to = m_from + int(a.dur * 1e9)
    for c in conns.values():
        c[7] = ns()
        c[0].send(req)
    lat = array.array("q")
    errors = 0
    cpu_snap = None
    t_snap = None
    while True:
        events = ep.poll(0.2)
        now = ns()
        if cpu_snap is None and now >= m_from:
            cpu_snap, t_snap = time.process_time(), now
        if now >= m_to:
            break
        for fd, _ev in events:
            c = conns[fd]
            n = c[0].recv_into(c[2][c[3]:])
            if n == 0:                                   # server closed: count it, reconnect
                errors += 1
                ep.unregister(fd)
                c[0].close()
                s = socket.create_connection((a.host, a.port))
                s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                s.setblocking(False)
                del conns[fd]
                nb = bytearray(1 << 20)
                conns[s.fileno()] = [s, nb, memoryview(nb), 0, 0, False, 0, ns()]
                ep.register(s.fileno(), select.EPOLLIN)
                s.send(req)
                continue
            c[3] += n
            buf = c[1]
            if c[4] == 0 and not c[5]:
                i = buf.find(b"\r\n\r\n", 0, c[3])
                if i < 0:
                    continue
                head = bytes(buf[:i]).lower()
                c[6] = int(head[9:12])
                j = head.find(b"content-length:")
                if j >= 0:
                    e = head.find(b"\r\n", j)
                    c[4] = i + 4 + int(head[j + 15:(e if e >= 0 else len(head))])
                else:
                    c[5] = True                          # chunked: ends with 0\r\n\r\n
            done = (c[3] >= c[4]) if c[4] else (bytes(buf[max(0, c[3] - 5):c[3]]) == b"0\r\n\r\n")
            if done:
                t = ns()
                bad = c[6] != 200 or b'"error"' in bytes(buf[:min(c[3], 200)])
                if m_from <= t < m_to:
                    lat.append(t - c[7])
                    errors += bad
                c[3] = c[4] = 0
                c[5] = False
                c[7] = ns()
                c[0].send(req)
    cpu_used = time.process_time() - (cpu_snap or 0.0)
    wall = (ns() - t_snap) / 1e9 if t_snap else 0.0
    print(json.dumps({"n": len(lat), "errors": errors, "cpu_s": cpu_used, "wall_s": wall,
                      "lat_b64": base64.b64encode(lat.tobytes()).decode()}))


def responder_main(a):
    """Trivial raw-socket responder: replays one recorded HTTP response per read."""
    resp = open(a.response, "rb").read()
    lsock = socket.socket()
    lsock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    lsock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
    lsock.bind((a.host, a.port))
    lsock.listen(1024)
    lsock.setblocking(False)
    ep = select.epoll()
    ep.register(lsock.fileno(), select.EPOLLIN)
    conns, pending = {}, {}
    while True:
        for fd, ev in ep.poll():
            if fd == lsock.fileno():
                try:
                    while True:
                        s, _ = lsock.accept()
                        s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                        s.setblocking(False)
                        conns[s.fileno()] = s
                        ep.register(s.fileno(), select.EPOLLIN)
                except BlockingIOError:
                    pass
                continue
            s = conns.get(fd)
            if s is None:
                continue
            if ev & select.EPOLLOUT and fd in pending:
                mv = pending[fd]
                try:
                    n = s.send(mv)
                except BlockingIOError:
                    continue
                if n < len(mv):
                    pending[fd] = mv[n:]
                else:
                    del pending[fd]
                    ep.modify(fd, select.EPOLLIN)
                continue
            if ev & select.EPOLLIN:
                try:
                    data = s.recv(65536)
                except OSError:                       # client went away (reset): drop the connection
                    data = b""
                if not data:
                    ep.unregister(fd)
                    s.close()
                    del conns[fd]
                    continue
                try:
                    n = s.send(resp)
                except BlockingIOError:
                    n = 0
                if n < len(resp):
                    pending[fd] = memoryview(resp)[n:]
                    ep.modify(fd, select.EPOLLIN | select.EPOLLOUT)


def raw_request(host, port, data, timeout=5.0):
    """One request on a fresh connection; returns the full response bytes (Content-Length framed)."""
    s = socket.create_connection((host, port), timeout=timeout)
    s.sendall(data)
    buf = b""
    while True:
        chunk = s.recv(1 << 20)
        if not chunk:
            break
        buf += chunk
        i = buf.find(b"\r\n\r\n")
        if i >= 0:
            head = buf[:i].lower()
            j = head.find(b"content-length:")
            if j >= 0:
                e = head.find(b"\r\n", j)
                cl = int(head[j + 15:(e if e >= 0 else len(head))])
                if len(buf) >= i + 4 + cl:
                    break
    s.close()
    return buf


def run_load(host, port, request_file, conns, warm, dur, n_gens):
    """Start n_gens generator processes (this interpreter, same namespace); merge results."""
    gens = max(1, min(n_gens, conns))
    share = [conns // gens + (1 if i < conns % gens else 0) for i in range(gens)]
    start_at = time.time() + 1.0
    procs = []
    for k in share:
        procs.append(subprocess.Popen(
            [sys.executable, "-I", os.path.abspath(__file__), "gen", "--host", host, "--port", str(port),
             "--request", request_file, "--conns", str(k), "--warm", str(warm), "--dur", str(dur),
             "--start-at", repr(start_at)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True))
    return procs, share


def collect_load(procs, dur, server_pid_, c0, t0_ns_holder=None):
    outs = []
    for p in procs:
        o, e = p.communicate(timeout=120)
        if p.returncode != 0:
            raise RuntimeError("generator failed: " + e[-500:])
        outs.append(json.loads(o))
    lat = array.array("q")
    for o in outs:
        a = array.array("q")
        a.frombytes(base64.b64decode(o["lat_b64"]))
        lat.extend(a)
    s = sorted(lat)
    n = len(s)
    gen_util = [o["cpu_s"] / o["wall_s"] if o["wall_s"] else 0 for o in outs]
    return {
        "requests": n, "rps": round(n / dur, 1), "errors": sum(o["errors"] for o in outs),
        "p50_ms": round(pct(s, 0.50) / 1e6, 4) if n else None, "p95_ms": round(pct(s, 0.95) / 1e6, 4) if n else None,
        "p99_ms": round(pct(s, 0.99) / 1e6, 4) if n else None, "max_ms": round(s[-1] / 1e6, 4) if n else None,
        "generators": len(outs), "gen_cpu_util_each": [round(u, 3) for u in gen_util], "gen_cpu_util_max": round(max(gen_util), 3),
    }


def one_load_run(host, port, request_file, conns, warm, dur, n_gens, spid):
    """Run one measured window; add the server's CPU use over the same window."""
    procs, share = run_load(host, port, request_file, conns, warm, dur, n_gens)
    # server CPU: sample at the start and end of the measured window (generators start at start_at+1s)
    ticks0 = wall0 = None
    if spid:
        # wait for the measured window to begin (start_at is ~1 s away; add the warm-up)
        time.sleep(1.0 + warm)
        ticks0, wall0 = cpu_ticks(spid), time.time()
        time.sleep(dur)
        ticks1, wall1 = cpu_ticks(spid), time.time()
    r = collect_load(procs, dur, spid, None)
    if spid:
        r["server_cpu_cores"] = round((ticks1 - ticks0) / TCK / (wall1 - wall0), 3)
    r["conns"] = conns
    r["gens"] = len(share)
    return r


def calibrate(host, port, kind, response_bytes, conns, warm, dur, n_gens, workdir, n_resp):
    """Generator ceiling against a trivial responder replaying this subject's exact answer."""
    rf = os.path.join(workdir, "resp_%s.bin" % kind)
    with open(rf, "wb") as fh:
        fh.write(response_bytes)
    req = open(os.path.join(workdir, "req_%s.bin" % kind), "rb").name
    resp = [subprocess.Popen([sys.executable, "-I", os.path.abspath(__file__), "responder", "--host", host,
                              "--port", str(port), "--response", rf]) for _ in range(n_resp)]
    try:
        time.sleep(0.5)
        r = one_load_run(host, port, req, conns, warm, dur, n_gens, None)
    finally:
        for p in resp:
            p.terminate()
            p.wait()
    return r


MODERN = "2026-07-28"     # the newest protocol revision: one self-contained POST, no initialize, no session
HTTP_KINDS = ("tools_list", "list_portals", "ping", "tools_list_modern")


def request_bytes(kind, host, port, token):
    """The exact request bytes for one kind; `token` None means no Authorization header."""
    meta = {"_meta": {"io.modelcontextprotocol/protocolVersion": MODERN, "io.modelcontextprotocol/clientCapabilities": {}}}
    if kind == "tools_list":
        body, pv, extra = {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}, PROTO, ""
    elif kind == "list_portals":
        body, pv, extra = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                           "params": {"name": "list_portals", "arguments": {}}}, PROTO, ""
    elif kind == "ping":      # no tool work at all: what is left is the server's per-request fixed cost
        body, pv, extra = {"jsonrpc": "2.0", "id": 1, "method": "ping"}, PROTO, ""
    elif kind == "tools_list_modern":
        body, pv, extra = {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": meta}, MODERN, "Mcp-Method: tools/list\r\n"
    else:
        raise ValueError(kind)
    raw = json.dumps(body, separators=(",", ":")).encode()
    head = "POST /mcp HTTP/1.1\r\nHost: %s:%d\r\n" % (host, port)
    if token:
        head += "Authorization: Bearer %s\r\n" % token
    head += ("Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n"
             "MCP-Protocol-Version: %s\r\n%sContent-Length: %d\r\n\r\n" % (pv, extra, len(raw)))
    return head.encode() + raw


def normalise_result(kind, result):
    """A result with the parts that legitimately differ between two servers removed: the
    one-second timestamp of list_portals and the `_meta` serverInfo the SDK adds on the modern wire."""
    r = json.loads(json.dumps(result))
    r.pop("_meta", None)
    if kind == "list_portals":
        r = strip_volatile(r)
    return r


def http_inner(a):
    """Runs INSIDE `unshare -rn`: loopback up, calibrate, then load each HTTP subject."""
    log = lambda m: print(m, file=sys.stderr, flush=True)
    lo_up()
    out = {"loopback": loopback_check()}
    log("loopback: %s" % out["loopback"])
    cap = json.load(open(a.capture))
    home, work = a.home, a.workdir
    os.makedirs(work, exist_ok=True)
    token = "3fa9c01d7be24856aa90c3d1e7f5b2084c6de91a07b35f28d4e6c0b9a1735e2f"
    host = "127.0.0.1"
    cap_http = os.path.join(work, "capture_http.json")      # written once the program's own HTTP answers are known
    # Sessions off: every request here stands alone, as in the reference server.
    ours_env = {"TN_MCP_LEGACY_SESSIONS": "0", "TN_MCP_TRANSPORT": "http", "TN_MCP_TOKEN": token, "TN_MCP_RPS": str(a.rps), "TN_MCP_BURST": str(a.rps)}
    subjects = [
        ("%s (as shipped: bearer on every request, RUST_LOG unset = info)" % CAPTURE_PROGRAM, "ours_default",
         [os.path.join(a.programs, CAPTURE_PROGRAM)], dict(ours_env), True),
        ("%s (same, RUST_LOG=warn)" % CAPTURE_PROGRAM, "ours_warn",
         [os.path.join(a.programs, CAPTURE_PROGRAM)], dict(ours_env, RUST_LOG="warn"), True),
    ]
    for spec in a.extra:
        nm, path = spec.split("=", 1)
        subjects.append(("%s (%s; same settings as the first row)" % (CAPTURE_PROGRAM, nm), "ours_" + nm, [path], dict(ours_env), True))
    subjects.append((REF + " (no token check)", "reference",
                     [sys.executable, "-I", REFERENCE_PY, "--capture", cap_http, "--transport", "http"], {}, False))
    out["subjects"] = []
    first_ours = None
    ours_len = {}
    for idx, (label, key, argv, env_extra, auth) in enumerate(subjects):
        port = 18100 + idx
        env = clean_env(home, env_extra)
        if key != "reference":
            env["TN_MCP_BIND"] = "%s:%d" % (host, port)
        else:
            argv = argv + ["--port", str(port)]
        srv = subprocess.Popen(argv, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        entry = {"label": label, "key": key, "pid": srv.pid, "exe": os.readlink("/proc/%d/exe" % srv.pid), "kinds": {}}
        try:
            reqs = {}
            for kind in HTTP_KINDS:
                reqs[kind] = request_bytes(kind, host, port, token if auth else None)
                with open(os.path.join(work, "req_%s.bin" % kind), "wb") as fh:
                    fh.write(reqs[kind])
            # wait until the server answers
            ready = None
            for _ in range(200):
                try:
                    ready = raw_request(host, port, reqs["tools_list"])
                    if ready.startswith(b"HTTP/1.1 200"):
                        break
                except OSError:
                    pass
                time.sleep(0.05)
            if key != "reference":                   # list_portals is live state: wait (untimed) until it settles
                t_w = time.time()
                while time.time() - t_w < 40:
                    b = raw_request(host, port, reqs["list_portals"]).split(b"\r\n\r\n", 1)[1]
                    if lp_settled(json.loads(b)["result"]):
                        break
                    time.sleep(1.0)
                entry["settle_wait_s"] = round(time.time() - t_w, 1)
            raw = {k: raw_request(host, port, reqs[k]) for k in reqs}
            for k, v in raw.items():
                with open(os.path.join(work, "raw_%s_%s.bin" % (key, k)), "wb") as fh:
                    fh.write(v)
            if key == "ours_default":
                # the reference replays what the program answers over HTTP, so both sides send the same payload
                first_ours = {k: json.loads(v.split(b"\r\n\r\n", 1)[1]) for k, v in raw.items()}
                ours_len = {k: len(v.split(b"\r\n\r\n", 1)[1]) for k, v in raw.items()}
                capture_http = dict(cap)
                capture_http["list_portals_result"] = first_ours["list_portals"]["result"]
                with open(cap_http, "w") as fh:
                    json.dump(capture_http, fh)
            for k, v in raw.items():
                st = int(v[9:12])
                bodyb = v.split(b"\r\n\r\n", 1)[1]
                head = v.split(b"\r\n\r\n", 1)[0].decode("latin1")
                entry["kinds"][k] = {"status": st, "response_total_bytes": len(v), "body_bytes": len(bodyb),
                                     "headers": head.split("\r\n")[1:], "body_is_error": b'"error"' in bodyb[:60]}
                try:
                    j = json.loads(bodyb)
                    got = j.get("result")
                    base = "tools_list" if k.startswith("tools_list") else k
                    if k.startswith("tools_list"):   # the tool definitions equal what the stdio capture holds
                        want = cap["tools_list_result"]["tools"]
                        entry["kinds"][k]["result_equals_capture"] = got["tools"] == want
                    # the program's own answer (first_ours) is the yardstick for the same request
                    if first_ours is not None:
                        ref_json = first_ours[k]["result"]
                        entry["kinds"][k]["json_equals_program_answer"] = normalise_result(base, got) == normalise_result(base, ref_json)
                        entry["kinds"][k]["body_bytes_program"] = ours_len[k]
                except Exception as e:
                    entry["kinds"][k]["result_equals_capture"] = "unparsable: %s" % e
                log("%s %s: status %d body %d bytes" % (key, k, st, len(bodyb)))
            for kind in HTTP_KINDS:
                entry["kinds"][kind]["runs"] = []
                # CALIBRATE this generator with the same response bytes and connection counts
                entry["kinds"][kind]["calibration"] = []
                for c in a.conns:
                    cal = calibrate(host, port + 500, kind, raw[kind], c, 0.5, a.cal_dur, a.gens, work, a.resp_procs)
                    entry["kinds"][kind]["calibration"].append(cal)
                    log("%s %s calibration conns=%d: %.0f rps (gen cpu max %.2f)" % (key, kind, c, cal["rps"], cal["gen_cpu_util_max"]))
                for c in a.conns:
                    r = one_load_run(host, port, os.path.join(work, "req_%s.bin" % kind), c, a.warm, a.dur, a.gens, srv.pid)
                    r["server_mem"] = proc_status(srv.pid)
                    ceil = [x for x in entry["kinds"][kind]["calibration"] if x["conns"] == c][0]["rps"]
                    r["calibrated_ceiling_rps"] = ceil
                    r["fraction_of_ceiling"] = round(r["rps"] / ceil, 3) if ceil else None
                    r["generator_bound"] = bool(r["gen_cpu_util_max"] >= 0.85 or (r["fraction_of_ceiling"] or 0) >= 0.8)
                    entry["kinds"][kind]["runs"].append(r)
                    log("%s %s conns=%d: %.0f rps p50 %.3f p99 %.3f err %d srvcpu %.2f gencpu %.2f ceil %.0f bound=%s" % (
                        key, kind, c, r["rps"], r["p50_ms"], r["p99_ms"], r["errors"], r.get("server_cpu_cores", -1),
                        r["gen_cpu_util_max"], ceil, r["generator_bound"]))
            entry["mem_final"] = proc_status(srv.pid)
        finally:
            srv.terminate()
            try:
                srv.wait(timeout=25)
            except subprocess.TimeoutExpired:
                srv.kill()
                srv.wait()
        out["subjects"].append(entry)
    with open(a.out, "w") as fh:
        json.dump(out, fh)


# --------------------------------------------------------------------------
# orchestration
# --------------------------------------------------------------------------
def program_versions(programs_dir, home):
    v = {}
    for name in PROGRAMS:
        r = subprocess.run(["unshare", "-rn", os.path.join(programs_dir, name), "--version"], capture_output=True, text=True, env=clean_env(home))
        v[name] = r.stdout.strip()
    return v


def do_all(a):
    log = lambda m: print(m, file=sys.stderr, flush=True)
    os.makedirs(a.out, exist_ok=True)
    home = os.path.join(a.out, "home")
    os.makedirs(home, exist_ok=True)
    quick = a.quick
    res = {"machine": machine_info(), "args": {k: v for k, v in vars(a).items() if k != "func"}}
    res["program_versions"] = program_versions(a.programs, home)
    versions = sorted({(v.split() or [v])[-1] for v in res["program_versions"].values()})
    if len(versions) != 1:
        log("WARNING: the programs report more than one version: %r" % (versions,))
    cap_path = os.path.join(a.out, "capture.json")
    cap = do_capture(a.programs, home, cap_path, log)
    res["capture_stable"] = cap["stable"]
    subjects = [Subject(REF, [a.python, "-I", REFERENCE_PY, "--capture", cap_path, "--transport", "stdio"])]
    subjects += [Subject(REF + " (SDK's OpenTelemetry middleware kept)",
                         [a.python, "-I", REFERENCE_PY, "--capture", cap_path, "--transport", "stdio", "--keep-otel"])]
    subjects += [Subject(n, [os.path.join(a.programs, n)]) for n in PROGRAMS]
    # the same program with the log level the HTTP suite also reports
    subjects += [Subject(CAPTURE_PROGRAM + " (RUST_LOG=warn)", [os.path.join(a.programs, CAPTURE_PROGRAM)], {"RUST_LOG": "warn"})]
    # diagnostic build(s) given with --extra NAME=PATH (for example the glibc build of the same tree)
    for spec in a.extra:
        nm, path = spec.split("=", 1)
        subjects += [Subject(CAPTURE_PROGRAM + " (" + nm + ")", [path])]
    res["stdio"] = stdio_suite(subjects, home, cap, 3 if quick else 30, 5 if quick else 50, 20 if quick else 500,
                               0.5 if quick else 3.0, log)
    res["stdio_load_after"] = os.getloadavg()
    # the answers each subject gave over stdio once settled: kept as files and compared with the program's
    pdir = os.path.join(a.out, "stdio_payloads")
    os.makedirs(pdir, exist_ok=True)
    base_names = [CAPTURE_PROGRAM]
    ref_names = [REF, REF + " (SDK's OpenTelemetry middleware kept)"]
    res["stdio_payload_check"] = {}
    for nm, pl in PAYLOAD.items():
        safe = nm.replace(" ", "_").replace("(", "").replace(")", "").replace("'", "").replace("=", "-")
        for k, line in pl.items():
            with open(os.path.join(pdir, "%s__%s.json" % (safe, k)), "wb") as fh:
                fh.write(line + b"\n")
    prog = PAYLOAD.get(CAPTURE_PROGRAM, {})
    for nm in ref_names:
        pl = PAYLOAD.get(nm)
        if not pl or not prog:
            continue
        chk = {"tools_list_bytes": [len(prog["tools_list"]), len(pl["tools_list"])],
               "tools_list_json_equal": json.loads(prog["tools_list"]) == json.loads(pl["tools_list"]),
               "tools_list_byte_equal": prog["tools_list"] == pl["tools_list"]}
        if "list_portals" in pl and "list_portals" in prog:
            x, y = json.loads(prog["list_portals"])["result"], json.loads(pl["list_portals"])["result"]
            chk.update({"list_portals_bytes": [len(prog["list_portals"]), len(pl["list_portals"])],
                        "list_portals_json_equal_ignoring_retrieved_at": strip_volatile(x) == strip_volatile(y),
                        "list_portals_byte_equal": prog["list_portals"] == pl["list_portals"]})
        res["stdio_payload_check"][nm] = chk
    # HTTP: everything (server and clients) inside ONE network namespace
    http_out = os.path.join(a.out, "http.json")
    cmd = ["unshare", "-rn", a.python, "-I", os.path.abspath(__file__), "http-inner", "--programs", a.programs,
           "--capture", cap_path, "--home", home, "--workdir", os.path.join(a.out, "httpwork"), "--out", http_out,
           "--warm", "0.5" if quick else "1", "--dur", "1" if quick else "10", "--cal-dur", "1" if quick else "3",
           "--gens", str(a.gens), "--resp-procs", str(a.resp_procs), "--rps", str(a.rps)]
    for spec in a.extra:
        cmd += ["--extra", spec]
    r = subprocess.run(cmd, env=clean_env(home))
    if r.returncode != 0:
        raise SystemExit("http-inner failed")
    res["http"] = json.load(open(http_out))
    res["finished_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    with open(os.path.join(a.out, "results.json"), "w") as fh:
        json.dump(res, fh, indent=1)
    log("wrote %s" % os.path.join(a.out, "results.json"))


# --------------------------------------------------------------------------
# report
# --------------------------------------------------------------------------
def f(v, d=2):
    return "n/a" if v is None else ("%.*f" % (d, v))


def do_report(a):
    res = json.load(open(os.path.join(a.out, "results.json")))
    m = res["machine"]
    L = []
    w = L.append
    w("# bench-compare results (provisional)\n")
    w("Run at %s. Machine: %s cores, %s, RAM %s, kernel %s; Python %s, mcp SDK %s; load average at start %s.\n" % (
        m["date_utc"], m["nproc"], m["cpu_model"], m["mem_total"], m["kernel"], m["python"], m["mcp_sdk"],
        ", ".join("%.2f" % x for x in m["loadavg"])))
    w("Programs: " + ", ".join(res["program_versions"].values()) + "\n")
    w("Capture (taken once list_portals had settled) stable across two calls: %s\n" % res["capture_stable"])
    st = res["stdio"]
    names = list(st.keys())
    w("## stdio: cold start (spawn to complete `initialize` answer, ms)\n")
    w("| subject | n | median | p95 | min | max | failed |\n|---|---|---|---|---|---|---|")
    for n in names:
        c = st[n]["cold_start"]
        w("| %s | %d | %s | %s | %s | %s | %d |" % (n, c["n"], f(c["median_ms"]), f(c["p95_ms"]), f(c["min_ms"]), f(c["max_ms"]), c["failed_initialize"]))
    w("\n## stdio: memory of the server pid (kB)\n")
    w("| subject | pid is server | tools | RSS after init+tools/list | HWM | PSS | RSS after loops | HWM after loops | PSS after loops |\n|---|---|---|---|---|---|---|---|---|")
    for n in names:
        s = st[n]
        a1, a2 = s["mem_after_init_tools_list"], s["mem_after_loops"]
        w("| %s | %s | %d | %d | %d | %s | %d | %d | %s |" % (n, os.path.basename(s["exe"]), s["n_tools"], a1["VmRSS"], a1["VmHWM"], a1.get("Pss", "n/a"),
                                                         a2["VmRSS"], a2["VmHWM"], a2.get("Pss", "n/a")))
    w("\n## stdio: tools/list round trip (ms) and answer size\n")
    w("| subject | n | median | p95 | p99 | min | response bytes | same tools as capture |\n|---|---|---|---|---|---|---|---|")
    for n in names:
        s = st[n]
        t = s["tools_list"]
        w("| %s | %d | %s | %s | %s | %s | %s | %s |" % (n, t["n"], f(t["median_ms"], 3), f(t["p95_ms"], 3), f(t["p99_ms"], 3), f(t["min_ms"], 3),
                                                       "/".join(str(b) for b in t["response_bytes"]), s["tools_equal_capture"]))
    w("\n## stdio: list_portals call round trip (ms)\n")
    w("| subject | n | median | p95 | p99 | min | response bytes | same result keys as capture | isError |\n|---|---|---|---|---|---|---|---|---|")
    for n in names:
        s = st[n]
        if "list_portals" not in s:
            w("| %s | no list_portals tool | | | | | | | |" % n)
            continue
        t = s["list_portals"]
        w("| %s | %d | %s | %s | %s | %s | %s | %s | %s |" % (n, t["n"], f(t["median_ms"], 3), f(t["p95_ms"], 3), f(t["p99_ms"], 3), f(t["min_ms"], 3),
                                                           "/".join(str(b) for b in t["response_bytes"]), s["list_portals_same_keys_as_capture"], s["list_portals_is_error"]))
    w("\n## stdio: sequential calls per second (one client, back to back)\n")
    w("| subject | tools/list calls/s | list_portals calls/s |\n|---|---|---|")
    for n in names:
        s = st[n]
        w("| %s | %s | %s |" % (n, s["seq_tools_list"]["calls_per_s"], s["seq_list_portals"]["calls_per_s"] if "seq_list_portals" in s else "n/a"))
    w("\n## stdio: payload check against the program (answers after list_portals settled)\n")
    w("```\n" + json.dumps(res.get("stdio_payload_check", {}), indent=1) + "\n```\n")
    h = res["http"]
    w("\n## HTTP (inside one network namespace; loopback check: %s)\n" % json.dumps(h["loopback"]))
    for e in h["subjects"]:
        w("### %s\n" % e["label"])
        for kind in HTTP_KINDS:
            k = e["kinds"][kind]
            w("`%s`: status %s, body %s bytes (the program's answer to the same request: %s bytes), JSON equal to the program's answer: %s, tool definitions equal capture: %s\n" % (
                kind, k["status"], k["body_bytes"], k.get("body_bytes_program"), k.get("json_equals_program_answer"), k.get("result_equals_capture")))
            w("| conns | req/s | p50 ms | p95 ms | p99 ms | errors | server CPU (cores) | gen CPU max | calibrated ceiling req/s | fraction | bound by generator | server RSS kB | HWM kB |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
            for r in k["runs"]:
                w("| %d | %s | %s | %s | %s | %d | %s | %s | %s | %s | %s | %s | %s |" % (
                    r["conns"], r["rps"], f(r["p50_ms"], 3), f(r["p95_ms"], 3), f(r["p99_ms"], 3), r["errors"], r.get("server_cpu_cores"),
                    r["gen_cpu_util_max"], r["calibrated_ceiling_rps"], r["fraction_of_ceiling"], "YES" if r["generator_bound"] else "no",
                    r["server_mem"].get("VmRSS"), r["server_mem"].get("VmHWM")))
            w("")
    open(os.path.join(a.out, "report.md"), "w").write("\n".join(L) + "\n")
    print("wrote", os.path.join(a.out, "report.md"))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("all")
    p.add_argument("--programs", default="target/x86_64-unknown-linux-musl/release", help="directory holding the tn-*-mcp programs")
    p.add_argument("--out", default="bench-out", help="output directory")
    p.add_argument("--python", default=sys.executable, help="interpreter for the reference server")
    p.add_argument("--gens", type=int, default=2, help="generator processes (HTTP)")
    p.add_argument("--resp-procs", type=int, default=2, help="responder processes for calibration")
    p.add_argument("--rps", type=int, default=1000000, help="TN_MCP_RPS and TN_MCP_BURST for the load test")
    p.add_argument("--quick", action="store_true", help="smoke test: tiny counts")
    p.add_argument("--extra", action="append", default=[], metavar="NAME=PATH",
                   help="one more build of tn-opendata-mcp to measure as a labelled variant (stdio and HTTP), for example glibc=/path/tn-opendata-mcp")
    p.set_defaults(func=do_all)
    p = sub.add_parser("report")
    p.add_argument("--out", default="bench-out")
    p.set_defaults(func=do_report)
    p = sub.add_parser("http-inner")
    for k, d in (("--programs", None), ("--capture", None), ("--home", None), ("--workdir", None), ("--out", None)):
        p.add_argument(k, default=d, required=True)
    p.add_argument("--warm", type=float, default=1.0)
    p.add_argument("--dur", type=float, default=10.0)
    p.add_argument("--cal-dur", type=float, default=3.0)
    p.add_argument("--gens", type=int, default=2)
    p.add_argument("--resp-procs", type=int, default=2)
    p.add_argument("--rps", type=int, default=1000000)
    p.add_argument("--conns", type=int, nargs="+", default=[1, 8, 32])
    p.add_argument("--extra", action="append", default=[])
    p.set_defaults(func=http_inner)
    p = sub.add_parser("gen")
    for k in ("--host", "--request"):
        p.add_argument(k, required=True)
    p.add_argument("--port", type=int, required=True)
    p.add_argument("--conns", type=int, required=True)
    p.add_argument("--warm", type=float, required=True)
    p.add_argument("--dur", type=float, required=True)
    p.add_argument("--start-at", type=float, required=True)
    p.set_defaults(func=gen_main)
    p = sub.add_parser("responder")
    p.add_argument("--host", required=True)
    p.add_argument("--port", type=int, required=True)
    p.add_argument("--response", required=True)
    p.set_defaults(func=responder_main)
    a = ap.parse_args()
    a.func(a)


if __name__ == "__main__":
    main()

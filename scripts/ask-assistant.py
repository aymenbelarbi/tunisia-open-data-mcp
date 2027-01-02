#!/usr/bin/env python3
"""Put the questions of tests/assistant-questions/ to a real assistant and check its answers.

    scripts/ask-assistant.py --programs target/release [--group geography] [--only B01,B02]
                             [--model NAME] [--out DIR]

The assistant is the Claude Code command-line client. It must be installed and signed in, and the
run is charged to that account. The three programs of `PROGRAMS` are started once, on the loopback
address, so that the questions share one cache and a publisher is asked for each file once. The
assistant sees the tools of all three, as a person who installed them does.

Two files are written to DIR (default: a new temporary directory):

  runs.jsonl   one line per question: the calls, their size, the answer and what the checks say
  summary.md   the table for docs/07-reference/ASSISTANT-QUESTIONS.md

    scripts/ask-assistant.py --check DIR/runs.jsonl

checks recorded answers again and asks nobody.

A check is a hint and not a verdict: read the answers of the lines it marks.
"""

import argparse, concurrent.futures, json, os, pathlib, re, secrets, socket, subprocess, sys, tempfile, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
QUESTIONS = ROOT / "tests/assistant-questions/questions.json"
PROGRAMS = ("tn-publications-mcp", "tn-opendata-mcp", "tn-geo-mcp")
SYSTEM = (
    "You are a helpful assistant. Answer in the language of the question, in a few sentences. "
    "Use the tools you are given for facts, and say so when they do not hold the answer."
)
# 1,234.5 or 1 234,5 or 1.234,5 or 1234.5, with Arabic digits turned into Latin ones first.
NUMBER = re.compile(r"\d{1,3}(?:[ \u00a0\u202f\u2009.,٬]\d{3})+(?:[.,٫]\d+)?|\d+(?:[.,٫]\d+)?")
DIGITS = str.maketrans("٠١٢٣٤٥٦٧٨٩", "0123456789")


def values(text):
    """Every number of a text, in each way its separators can be read, with the step of its last
    digit: 9.25 is (9.25, 0.01)."""
    found = []
    for match in NUMBER.finditer(text.translate(DIGITS)):
        raw = match.group()
        bare = re.sub(r"[ \u00a0\u202f\u2009]", "", raw.replace("٬", ",").replace("٫", "."))
        marks = [c for c in bare if c in ".,"]
        if not marks:
            plain = [bare]
        elif len(set(marks)) == 2:  # 1,234.5 and 1.234,5: the last mark is the decimal one
            plain = [bare.replace(marks[0], "").replace(marks[-1], ".")]
        elif len(marks) > 1:  # 1,234,567
            plain = [bare.replace(marks[0], "")]
        else:  # 1,234 is a thousand or a little over one; 82,1 is a decimal
            whole, part = bare.split(marks[0])
            plain = [f"{whole}.{part}"] + ([whole + part] if len(part) == 3 else [])
        found.append((raw, [(float(p), 10.0 ** -len(p.partition(".")[2])) for p in plain]))
    return found


def is_the(ways, figure):
    """Whether a number of an answer is this figure, rounded or cut to the digits it shows. An
    answer may give billions where the file gives millions, and a law prints whole dinars."""
    return any(
        abs(value * scale - figure) <= step * scale * 1.001
        for value, step in ways
        for scale in (1e-6, 1.0, 1e3, 1e6, 1e9)
    )


def says(answer, figure):
    return any(is_the(ways, figure) for _, ways in values(answer))


def numbers_in(text):
    """Every number of a tool's answer: those of its JSON, and those inside its sentences."""
    try:
        waiting, found = [json.loads(text)], set()
    except ValueError:
        return {v for _, ways in values(text) for v, _ in ways}
    while waiting:
        item = waiting.pop()
        if isinstance(item, dict):
            waiting += item.values()
            # A distance in kilometres is often told in metres.
            found |= {v * 1000 for k, v in item.items() if k.endswith("_km") and isinstance(v, (int, float))}
            # A quantity of trade is often told in tonnes.
            per_tonne = {"100 kg": 10, "kg": 1000}.get(item.get("quantity_unit"))
            if per_tonne:
                found |= {line["quantity"] / per_tonne for line in item.get("lines", []) if line.get("quantity")}
        elif isinstance(item, list):
            waiting += item
        elif isinstance(item, str):
            found |= {v for _, ways in values(item) for v, _ in ways}
        elif isinstance(item, (int, float)) and not isinstance(item, bool):
            found.add(float(item))
    return found


def unexplained(answer, sources):
    """Figures over 31 that no tool returned, and that are not worked out from two that were.

    A difference, a share, a multiple or a change in per cent counts only when the answer quotes
    both figures it comes from. Smaller numbers are dates, counts and shares, and stay for the
    reader to check.
    """
    known = {abs(v) for text in sources for v in numbers_in(text) if v}
    known |= {v * 100 for v in known if v < 2}
    quoted, left = set(), []
    for raw, ways in values(answer):
        if raw.isdigit() and 1900 <= int(raw) <= 2100:  # a year
            continue
        same = {k for k in known if is_the(ways, k)}
        if len(raw) > 2:
            quoted |= same
        if not same and max(v for v, _ in ways) > 31:
            left.append((raw, ways))
    made = set()
    for a in quoted:
        for b in quoted - {a}:
            made |= {abs(a - b), a + b, 100 * a / b, a / b, abs(100 * (a / b - 1))}
    return [raw for raw, ways in left if not any(is_the(ways, m) for m in made)]


def start(program, folder, token, log):
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    child = subprocess.Popen(
        [str(folder / program)],
        # Two portals answer over HTTP only. A program on a person's own computer reads them.
        env={**os.environ, "TN_MCP_TRANSPORT": "http", "TN_MCP_BIND": f"127.0.0.1:{port}",
             "TN_MCP_TOKEN": token, "TN_REFUSE_PLAINTEXT": "0"},
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=log,
    )
    for _ in range(100):
        if child.poll() is not None:
            sys.exit(f"{program} stopped at once; its log is {log.name}")
        try:
            socket.create_connection(("127.0.0.1", port), 0.2).close()
            return child, f"http://127.0.0.1:{port}/mcp"
        except OSError:
            time.sleep(0.1)
    sys.exit(f"{program} did not open its port")


def ask(question, config, model, work):
    command = [
        "claude", "-p", question["question"], "--model", model, "--system-prompt", SYSTEM,
        "--mcp-config", str(config), "--strict-mcp-config", "--setting-sources", "", "--tools", "",
        "--allowedTools", *(f"mcp__{name}" for name in PROGRAMS),
        "--output-format", "stream-json", "--verbose",
    ]
    done = subprocess.run(command, cwd=work, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=300)
    calls, by_id, answer, cost = [], {}, "", 0.0
    for line in done.stdout.splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue
        if event.get("type") == "result":
            answer, cost = event.get("result") or "", event.get("total_cost_usd") or 0.0
        content = event.get("message", {}).get("content")
        for block in content if isinstance(content, list) else []:
            if block.get("type") == "tool_use" and block["name"].startswith("mcp__"):
                _, program, tool = block["name"].split("__", 2)
                call = {"program": program, "tool": tool, "arguments": block["input"], "size": 0, "error": False, "text": ""}
                calls.append(call)
                by_id[block["id"]] = call
            elif block.get("type") == "tool_result" and block.get("tool_use_id") in by_id:
                body = block.get("content")
                if isinstance(body, list):
                    body = "\n".join(p.get("text", "") for p in body if isinstance(p, dict))
                by_id[block["tool_use_id"]].update(text=str(body), size=len(str(body)), error=bool(block.get("is_error")))
    return {**question, "calls": calls, "answer": answer, "cost": cost, "exit": done.returncode, "stderr": done.stderr[-400:]}


def judge(run):
    """The four rules of the run, as far as a program can tell."""
    calls, marks = run["calls"], []
    first = calls[0] if calls else None
    if run["group"] in ("budget", "month", "law", "energy", "prices", "rain", "partner", "water"):
        if not first or first["program"] != run["program"]:
            marks.append("another program came first")
        read = [c for c in calls if c["tool"] in ("read_publication_table", "read_publication_text", "get_foreign_trade", "fetch")]
        # `or` names a second publication that prints the same figures.
        right = [p.split("/")[1] for p in (run["publication"], run.get("or")) if p]
        if not any(p in json.dumps(c["arguments"]) for c in read for p in right):
            marks.append("the publication was not read")
        marks += [f"{figure} is not in the answer" for figure in run["figures"] if not says(run["answer"], figure)]
        if len(calls) > 2:
            marks.append(f"{len(calls)} calls")
    elif run["group"] == "inside Tunisia":
        # These sites answer in Tunisia only. Elsewhere a run can tell whether the right table was
        # asked for, and not what an answer makes of it.
        asked = [c for c in calls if c["tool"] not in ("list_publications", "search")]
        if not asked or asked[0]["tool"] not in run["tools"]:
            marks.append(f"first call: {asked[0]['tool']}" if asked else "no call")
        elif not any(p in json.dumps(asked[0]["arguments"]) for p in run["publications"]):
            marks.append("another publication was asked for")
    elif run["group"] == "other program":
        if not first or first["program"] != run["program"] or first["tool"] not in run["tools"]:
            marks.append(f"first call: {first['program']} {first['tool']}" if first else "no call")
    elif run["group"] == "geography":
        if not first or first["program"] != run["program"] or first["tool"] not in run["tools"]:
            marks.append(f"first call: {first['program']} {first['tool']}" if first else "no call")
        marks += [f"{figure} is not in the answer" for figure in run.get("figures", []) if not says(run["answer"], figure)]
        # Each list holds the spellings of one name, in the three languages.
        told = run["answer"].casefold()
        marks += [f"{names[0]} is not in the answer" for names in run.get("words", []) if not any(n.casefold() in told for n in names)]
        if len(calls) > 2:
            marks.append(f"{len(calls)} calls")
    odd = unexplained(run["answer"], [c["text"] for c in calls] + [run["question"]])
    if odd:
        marks.append("not returned by a tool: " + ", ".join(odd))
    return marks


def report(runs, out):
    rows = []
    with open(out / "runs.jsonl", "w", encoding="utf-8") as stream:
        for run in runs:
            run["marks"] = judge(run)
            stream.write(json.dumps(run, ensure_ascii=False) + "\n")
            calls = "; ".join(f"`{c['tool']}`" + (" (error)" if c["error"] else "") for c in run["calls"]) or "none"
            rows.append(f"| {run['id']} | {run['language']} | {run['question']} | {calls} | {sum(c['size'] for c in run['calls']):,} | {'; '.join(run['marks']) or 'ok'} |")
    clear = sum(1 for run in runs if not run["marks"])
    text = "| Id | Language | Question | Calls | Characters returned | Checks |\n|---|---|---|---|---:|---|\n" + "\n".join(rows)
    (out / "summary.md").write_text(text + "\n", encoding="utf-8")
    print(f"{clear} of {len(runs)} without a mark, {sum(r['cost'] for r in runs):.2f} USD at list prices\n{out}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--programs", type=pathlib.Path)
    parser.add_argument("--check", type=pathlib.Path)
    parser.add_argument("--only", default="")
    parser.add_argument("--group", default="", help="every group whose name begins with this")
    parser.add_argument("--model", default="sonnet")
    parser.add_argument("--out", type=pathlib.Path)
    parser.add_argument("--at-once", type=int, default=4)
    given = parser.parse_args()
    if given.check:
        lines = given.check.read_text(encoding="utf-8").splitlines()
        return report([json.loads(line) for line in lines], given.check.parent)
    if not given.programs:
        parser.error("--programs or --check is needed")
    out = given.out or pathlib.Path(tempfile.mkdtemp(prefix="ask-assistant-"))
    work = out / "work"
    work.mkdir(parents=True, exist_ok=True)
    questions = json.loads(QUESTIONS.read_text(encoding="utf-8"))["questions"]
    questions = [q for q in questions if q["group"].startswith(given.group)]
    if given.only:
        wanted = set(given.only.split(","))
        questions = [q for q in questions if q["id"] in wanted]
    token, children, servers = secrets.token_hex(32), [], {}
    try:
        for program in PROGRAMS:
            child, url = start(program, given.programs.resolve(), token, open(out / f"{program}.log", "w"))
            children.append(child)
            servers[program] = {"type": "http", "url": url, "headers": {"Authorization": f"Bearer {token}"}}
        config = out / "mcp.json"
        config.touch(mode=0o600)
        config.write_text(json.dumps({"mcpServers": servers}))
        with concurrent.futures.ThreadPoolExecutor(given.at_once) as pool:
            runs = list(pool.map(lambda q: ask(q, config, given.model, work), questions))
    finally:
        for child in children:
            child.terminate()
        (out / "mcp.json").unlink(missing_ok=True)
    report(runs, out)


if __name__ == "__main__":
    main()

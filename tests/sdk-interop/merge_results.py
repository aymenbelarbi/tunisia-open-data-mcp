#!/usr/bin/env python3
"""Merge the per-client result files of one run into results.json and results.md.

Reads <out>/{python,ts}-{stdio,http}.json (written by python_client.py and ts_client.mjs) and writes
  <out>/results.json   {meta, summary, records:[{program,client,transport,mode,check,status,detail,data,ms}]}
  <out>/results.md     one table per client x transport x mode (rows: checks, columns: programs;
                       P pass, F fail, - skipped), then every failure with its raw message.
Exit status 1 when any record failed or when an expected result file is missing.

Usage: merge_results.py OUT_DIR [--expect python-stdio,python-http,ts-stdio,ts-http]
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

SHORT = {"P": "pass", "F": "fail", "-": "skipped"}
CODE = {"pass": "P", "fail": "F", "skipped": "-"}


def main() -> int:
    args = sys.argv[1:]
    if not args:
        print(__doc__)
        return 2
    out = Path(args[0])
    expect = ["python-stdio", "python-http", "ts-stdio", "ts-http"]
    if "--expect" in args:
        expect = args[args.index("--expect") + 1].split(",")
    records, metas, missing = [], {}, []
    for name in expect:
        f = out / f"{name}.json"
        if not f.exists():
            missing.append(name)
            continue
        d = json.loads(f.read_text())
        metas[name] = d["meta"]
        records.extend(d["records"])
    counts = Counter(r["status"] for r in records)
    summary = {"records": len(records), **dict(counts), "missing_result_files": missing}
    (out / "results.json").write_text(json.dumps({"meta": metas, "summary": summary, "records": records}, indent=1))

    groups = defaultdict(list)
    for r in records:
        groups[(r["client"], r["transport"], r["mode"])].append(r)
    md = ["# SDK interoperability results", "",
          f"{summary['records']} records: {counts.get('pass', 0)} pass, {counts.get('fail', 0)} fail, {counts.get('skipped', 0)} skipped."
          + (f" MISSING result files: {', '.join(missing)}." if missing else ""), "",
          "P pass, F fail, - skipped. Columns are the programs without the `tn-` prefix and `-mcp` suffix.", ""]
    for key in sorted(groups):
        client, transport, mode = key
        rs = groups[key]
        progs = sorted({r["program"] for r in rs})
        checks = sorted({r["check"] for r in rs})
        cell = {(r["program"], r["check"]): CODE[r["status"]] for r in rs}
        md += [f"## {client} / {transport} / {mode}", "",
               "| check | " + " | ".join(p.removeprefix("tn-").removesuffix("-mcp") for p in progs) + " |",
               "|---|" + "---|" * len(progs)]
        for c in checks:
            md.append(f"| `{c}` | " + " | ".join(cell.get((p, c), "?") for p in progs) + " |")
        md.append("")
    fails = [r for r in records if r["status"] == "fail"]
    md += [f"## Failures ({len(fails)})", ""]
    if not fails:
        md.append("None.")
    for r in fails:
        md += [f"- `{r['client']}/{r['transport']}/{r['mode']}` `{r['program']}` `{r['check']}`: {r['detail']}"]
    (out / "results.md").write_text("\n".join(md) + "\n")
    print(f"results: {summary}")
    return 1 if (fails or missing) else 0


if __name__ == "__main__":
    sys.exit(main())

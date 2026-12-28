#!/bin/sh
# Run the whole bench-compare measurement offline.
#
#   run.sh [PROGRAMS_DIR] [OUT_DIR] [extra bench.py options, e.g. --quick]
#
# PROGRAMS_DIR  directory holding tn-{agridata,datagovtn,environnement,ins,interieur,
#               openculture,opendata,publications,transport}-mcp   (default: target/x86_64-unknown-linux-musl/release)
# OUT_DIR       receives results.json, report.md, capture.json, http.json  (default: bench-out)
# PYTHON        interpreter with the official `mcp` SDK 2.x for the reference server (default: python3)
#
# Nothing is downloaded and nothing outside the machine is contacted: every start of a
# subject happens inside `unshare -rn` (a network namespace with no outside network).
# Run it twice, in separate invocations and separate OUT_DIRs, to see run-to-run variation.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
programs=${1:-target/x86_64-unknown-linux-musl/release}
out=${2:-bench-out}
[ $# -ge 2 ] && shift 2 || shift $#
py=${PYTHON:-python3}

command -v unshare >/dev/null || { echo "unshare is required" >&2; exit 1; }
unshare -rn true || { echo "unshare -rn does not work here (user namespaces disabled?)" >&2; exit 1; }
for p in agridata datagovtn environnement ins interieur openculture opendata publications transport; do
  [ -x "$programs/tn-$p-mcp" ] || { echo "missing $programs/tn-$p-mcp" >&2; exit 1; }
  unshare -rn "$programs/tn-$p-mcp" --version
done
# -I: isolated mode, so no PYTHON* variable or current directory can shadow a module
"$py" -I "$here/bench.py" all --programs "$programs" --out "$out" --python "$py" "$@"
"$py" -I "$here/bench.py" report --out "$out"
echo "results: $out/results.json  report: $out/report.md"

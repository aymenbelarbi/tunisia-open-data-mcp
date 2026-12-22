#!/bin/sh
# Install the four reference servers into a scratch directory and run outside.py.
#
#   outside.sh [PROGRAMS_DIR] [OUT_DIR] [extra `outside.py run` options, e.g. --quick]
#
# PROGRAMS_DIR  directory holding the tn-*-mcp programs (default: target/x86_64-unknown-linux-musl/release)
# OUT_DIR       receives the installed packages, subjects.json, results.json and report.md
#               (default: bench-outside). Keep it out of the repository.
#
# The installation needs npm, python3 with venv, and the two package registries. It is skipped
# for what is already in OUT_DIR. The measurement runs offline, as run.sh does. Only the named
# packages are pinned; their own dependencies are whatever the registries resolve.
set -eu
EVERYTHING_VERSION=1.0.0
MEMORY_VERSION=1.0.0
FILESYSTEM_VERSION=1.0.0
TS_SDK_VERSION=1.32.3
TIME_VERSION=2026.12.18
PY_SDK_VERSION=2.4.0

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
programs=${1:-target/x86_64-unknown-linux-musl/release}
out=${2:-bench-outside}
[ $# -ge 2 ] && shift 2 || shift $#
mkdir -p "$out/node" "$out/empty"
out=$(CDPATH= cd -- "$out" && pwd)
node=$(command -v node)

if [ ! -d "$out/node/node_modules" ]; then
  npm install --prefix "$out/node" \
    "@modelcontextprotocol/server-everything@$EVERYTHING_VERSION" \
    "@modelcontextprotocol/server-memory@$MEMORY_VERSION" \
    "@modelcontextprotocol/server-filesystem@$FILESYSTEM_VERSION" \
    "@modelcontextprotocol/sdk@$TS_SDK_VERSION"
fi
if [ ! -x "$out/venv/bin/python" ]; then
  python3 -m venv "$out/venv"
  "$out/venv/bin/python" -m pip install "mcp-server-time==$TIME_VERSION" "mcp==$PY_SDK_VERSION"
fi

# The package strings of the example name these versions and Node 22.23.5 / Python 3.13.18.
sed -e "s|/opt/node22/bin/node|$node|g" \
    -e "s|NODE_MODULES|$out/node/node_modules|g" \
    -e "s|VENV|$out/venv|g" \
    -e "s|EMPTY_DIR|$out/empty|g" \
    -e "s|OUT/|$out/|g" \
    "$here/outside-subjects.example.json" >"$out/subjects.json"

python3 -I "$here/outside.py" run --programs "$programs" --subjects "$out/subjects.json" --out "$out" "$@"
python3 -I "$here/outside.py" report --out "$out"
echo "results: $out/results.json  report: $out/report.md"

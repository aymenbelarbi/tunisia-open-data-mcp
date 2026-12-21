#!/bin/sh
# Run the official Python and TypeScript MCP SDK clients against the eight tn-*-mcp programs, offline.
#
#   run.sh OUT_DIR [--programs DIR] [--node-modules DIR] [--only a,b] [--rps N] [--burst N] [--jobs N]
#
# Defaults (all overridable):
#   programs      $TN_PROGRAMS_DIR, else <repo>/target/x86_64-unknown-linux-musl/release
#   node-modules  $TN_NODE_MODULES, else the first of these that holds @modelcontextprotocol/client:
#                 the first entry of $NODE_PATH, then <repo>/scripts/widget-check/node_modules
#                 (`npm ci` there installs the pinned client)
#   python        $PYTHON, else python3 (needs the `mcp` 2.x SDK, jsonschema, anyio)
#   node          $NODE, else node
#
# Every start of a program is inside `unshare -rn` (no interface but lo, no routes):
#   stdio  each client spawns `unshare -rn <program>`;
#   http   the whole client process is started under `unshare -rn`, loopback is brought up inside
#          it (loopback_up.py), the client starts its server there and talks to 127.0.0.1.
# The run first checks that the namespace works and refuses to go on otherwise. It contacts no host.
#
# Writes OUT_DIR/results.json, OUT_DIR/results.md and the four per-client files
# (python-stdio.json, python-http.json, ts-stdio.json, ts-http.json). Exit 0 only if every check
# passed or was skipped; 1 if any check failed; 2 on a usage or environment problem.
set -u

HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)
PROGRAMS=${TN_PROGRAMS_DIR:-$REPO/target/x86_64-unknown-linux-musl/release}
NODE_MODULES=${TN_NODE_MODULES:-}
if [ -z "$NODE_MODULES" ]; then
  # The first of these that holds the TypeScript client.
  for d in "${NODE_PATH%%:*}" "$REPO/scripts/widget-check/node_modules"; do
    if [ -n "$d" ] && [ -d "$d/@modelcontextprotocol/client" ]; then NODE_MODULES=$d; break; fi
  done
fi
PYTHON=${PYTHON:-python3}
NODE=${NODE:-node}
ONLY=""; RPS=""; BURST=""; JOBS=4

[ $# -ge 1 ] || { sed -n '2,25p' "$0"; exit 2; }
OUT=$1; shift
while [ $# -gt 0 ]; do
  case $1 in
    --programs) PROGRAMS=$2; shift 2;;
    --node-modules) NODE_MODULES=$2; shift 2;;
    --only) ONLY=$2; shift 2;;
    --rps) RPS=$2; shift 2;;
    --burst) BURST=$2; shift 2;;
    --jobs) JOBS=$2; shift 2;;
    *) echo "run.sh: unknown argument $1" >&2; exit 2;;
  esac
done
[ -n "$NODE_MODULES" ] && [ -d "$NODE_MODULES/@modelcontextprotocol/client" ] || { echo "run.sh: no @modelcontextprotocol/client under $NODE_MODULES; run npm ci in scripts/widget-check, or give --node-modules" >&2; exit 2; }
[ -d "$PROGRAMS" ] || { echo "run.sh: programs directory not found: $PROGRAMS" >&2; exit 2; }
mkdir -p "$OUT" || exit 2
OUT=$(cd "$OUT" && pwd)

# Preflight: a namespace we can create, with only lo and no routes, and a loopback that works.
unshare -rn "$PYTHON" -I "$HERE/loopback_up.py" || { echo "run.sh: cannot create an isolated network namespace; refusing to run" >&2; exit 2; }

# Record the version each program reports.
for p in "$PROGRAMS"/tn-*-mcp; do printf '%s %s\n' "$(basename "$p")" "$(unshare -rn "$p" --version)"; done > "$OUT/versions.txt"

EXTRA=""; [ -n "$ONLY" ] && EXTRA="--only $ONLY"
HTTPX=""; [ -n "$RPS" ] && HTTPX="$HTTPX --rps $RPS"; [ -n "$BURST" ] && HTTPX="$HTTPX --burst $BURST"
rm -f "$OUT"/python-*.json "$OUT"/ts-*.json
FAIL=0
step() { desc=$1; shift; echo "== $desc"; "$@"; rc=$?; [ $rc -ge 2 ] && { echo "run.sh: $desc exited $rc (refusal or crash)" >&2; FAIL=2; }; return 0; }

# $EXTRA / $HTTPX are word-split on purpose (flags without spaces inside).
# shellcheck disable=SC2086
step "python stdio" "$PYTHON" -I "$HERE/python_client.py" --transport stdio --programs "$PROGRAMS" --out "$OUT" --jobs "$JOBS" $EXTRA
# shellcheck disable=SC2086
step "python http"  unshare -rn "$PYTHON" -I "$HERE/python_client.py" --transport http --programs "$PROGRAMS" --out "$OUT" --jobs "$JOBS" $EXTRA $HTTPX
# shellcheck disable=SC2086
step "ts stdio"     "$NODE" "$HERE/ts_client.mjs" --transport stdio --programs "$PROGRAMS" --node-modules "$NODE_MODULES" --out "$OUT" --jobs "$JOBS" $EXTRA
# TS under a fresh namespace: bring lo up first (node has no ioctl), then exec the client.
# shellcheck disable=SC2086
step "ts http"      unshare -rn sh -c '"$1" -I "$2" && shift 2 && exec "$@"' sh "$PYTHON" "$HERE/loopback_up.py" \
                      "$NODE" "$HERE/ts_client.mjs" --transport http --programs "$PROGRAMS" --node-modules "$NODE_MODULES" --out "$OUT" --jobs "$JOBS" $EXTRA $HTTPX

"$PYTHON" -I "$HERE/merge_results.py" "$OUT"
RC=$?
[ "$FAIL" -ne 0 ] && RC=2
exit $RC

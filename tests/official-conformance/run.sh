#!/bin/sh
# Run the official MCP conformance suite and the MCP Inspector command line against the
# tn-*-mcp programs and the test fixture, with no network (#511).
#
#   run.sh [--programs DIR] [--fixture PATH] [--out DIR] [--only a,b] [--install]
#
# Defaults, where <target> is $CARGO_TARGET_DIR or else <repo>/target:
#   --programs  <target>/release
#   --fixture   <target>/release/tn-conformance-fixture
#   --out       <target>/official-conformance; what an earlier run left there is removed
#   --only      every subject. Give names to run fewer: the programs, tn-conformance-fixture
#   --install   run `npm ci --ignore-scripts --no-audit --no-fund` in this directory first.
#               It is the only step that leaves the machine (the npm registry), and it comes
#               before anything is started. Without the option the run refuses to start
#               unless the two pinned packages are installed.
#
# The suite (@modelcontextprotocol/conformance, pinned in package.json) tests a server over
# Streamable HTTP and cannot send a bearer token, and the programs refuse to serve HTTP
# without one. So each subject is started on 127.0.0.1 with a random token, auth-proxy.mjs is
# started in front of it to add the token, and the suite is pointed at the proxy. That is
# done for every subject at `--spec-version 2025-11-25` and at the suite's default revision
# (2026-07-28), each time with the baseline of that run: the checks that do not apply to it,
# put together by baseline.mjs from the files under baseline/. Then inspector.mjs runs the
# MCP Inspector command line against each program over stdio: it compares the tool names
# with the golden files and calls `list_portals` where a program has that tool.
#
# No portal is contacted and no packet leaves the machine: after the install step the script
# starts itself again inside `unshare -rn`, a network namespace with no interface but
# loopback, and stops unless it finds itself in one. The programs are also given proxy
# variables that point at a closed local port.
#
# Writes, under the output directory:
#   summary.json  every run and every count, for a program to read
#   report.md     one row per subject and revision: checks passed, failed and baselined,
#                 failed and not baselined, warnings; then the checks outside the baseline
#   suite/SUBJECT/REVISION/  the baseline given, the suite's own files and console output,
#                 the logs of the subject and of the proxy
#   inspector/PROGRAM/       what the Inspector printed
#
# Exit status: 0 when no check failed or warned outside its baseline, no baseline entry is
# stale or unused, and every check of the Inspector part held; 1 when one of those is not
# so; 2 on a usage or environment problem, or when a run did not complete.
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)
TARGET=${CARGO_TARGET_DIR:-$REPO/target}
PROGRAMS=$TARGET/release
FIXTURE=$TARGET/release/tn-conformance-fixture
OUT=$TARGET/official-conformance
ONLY=""
INSTALL=0
NODE=${NODE:-node}
PYTHON=${PYTHON:-python3}
CONFORMANCE=$HERE/node_modules/.bin/conformance

# The ten programs, each with whether it declares the `resources` capability, which
# decides the baseline files it gets. A program in the wrong group shows in the run: its
# `resources-list` check fails outside the baseline, or baselined checks pass.
SUBJECTS='tn-opendata-mcp with-resources
tn-agridata-mcp with-resources
tn-datagovtn-mcp with-resources
tn-openculture-mcp with-resources
tn-transport-mcp with-resources
tn-ins-mcp without-resources
tn-interieur-mcp without-resources
tn-environnement-mcp without-resources
tn-publications-mcp without-resources
tn-geo-mcp without-resources'
FIXTURE_NAME=tn-conformance-fixture

# The revisions. The second is the suite's default: it is run without --spec-version, and
# its baseline files are under the revision the suite's help names as that default.
REVISIONS='2025-11-25 2026-07-28'

usage() { sed -n '2,42p' "$0"; }
die() {
  echo "run.sh: $*" >&2
  exit 2
}

for argument in "$@"; do
  case $argument in
    -h | --help)
      usage
      exit 0
      ;;
  esac
done
while [ $# -gt 0 ]; do
  case $1 in
    --programs | --fixture | --out | --only)
      [ $# -ge 2 ] || die "$1 takes a value"
      case $1 in
        --programs) PROGRAMS=$2 ;;
        --fixture) FIXTURE=$2 ;;
        --out) OUT=$2 ;;
        --only) ONLY=$2 ;;
      esac
      shift 2
      ;;
    --install)
      INSTALL=1
      shift
      ;;
    *) die "unknown argument $1 (--help prints the options)" ;;
  esac
done

selected() { # NAME: whether --only leaves it in
  [ -n "$ONLY" ] || return 0
  case ",$ONLY," in
    *",$1,"*) return 0 ;;
  esac
  return 1
}

# ---- before the namespace: the arguments, the tools, the pinned packages ---------------------
if [ "${TN_OC_INSIDE:-}" != 1 ]; then
  [ -d "$PROGRAMS" ] ||
    die "programs directory not found: $PROGRAMS (build with cargo build --release --locked, or give --programs)"
  PROGRAMS=$(cd "$PROGRAMS" && pwd)
  found=0
  while read -r name _; do
    selected "$name" || continue
    [ -x "$PROGRAMS/$name" ] || die "$PROGRAMS/$name is missing or not executable"
    found=$((found + 1))
  done << EOF
$SUBJECTS
EOF
  if selected "$FIXTURE_NAME"; then
    [ -x "$FIXTURE" ] ||
      die "fixture not found: $FIXTURE (build with cargo build --release --locked -p tn-conformance --bin $FIXTURE_NAME, or give --fixture)"
    FIXTURE=$(cd "$(dirname "$FIXTURE")" && pwd)/$(basename "$FIXTURE")
    found=$((found + 1))
  fi
  [ "$found" -gt 0 ] || die "--only $ONLY names no subject"
  for tool in "$NODE" "$PYTHON" unshare timeout; do
    command -v "$tool" > /dev/null || die "$tool is needed and was not found"
  done

  if [ "$INSTALL" -eq 1 ]; then
    echo "== npm ci (the one step that uses the network)"
    (cd "$HERE" && npm ci --ignore-scripts --no-audit --no-fund) || die "npm ci failed"
  fi
  for package in @modelcontextprotocol/conformance @modelcontextprotocol/inspector; do
    pinned=$("$NODE" -p 'require(process.argv[1]).dependencies[process.argv[2]]' "$HERE/package.json" "$package")
    installed=$("$NODE" -p 'require(process.argv[1]).version' "$HERE/node_modules/$package/package.json" 2> /dev/null) ||
      installed=nothing
    [ "$installed" = "$pinned" ] ||
      die "$package is pinned to $pinned and $installed is installed; run this with --install, or npm ci --ignore-scripts --no-audit --no-fund in $HERE"
  done

  mkdir -p "$OUT" || die "cannot create $OUT"
  OUT=$(cd "$OUT" && pwd)

  # Everything from here on happens where there is no network to reach.
  unshare -rn true 2> /dev/null ||
    die "cannot create a network namespace with unshare -rn; refusing to run"
  if [ -n "$ONLY" ]; then
    TN_OC_INSIDE=1 exec unshare -rn "$0" --programs "$PROGRAMS" --fixture "$FIXTURE" --out "$OUT" --only "$ONLY"
  fi
  TN_OC_INSIDE=1 exec unshare -rn "$0" --programs "$PROGRAMS" --fixture "$FIXTURE" --out "$OUT"
fi

# ---- inside the namespace --------------------------------------------------------------------
# loopback_up.py brings `lo` up and fails unless `lo` is the only interface and there is no
# route, so setting TN_OC_INSIDE by hand does not get a run outside a namespace.
ISOLATION=$("$PYTHON" -I "$REPO/tests/sdk-interop/loopback_up.py") ||
  die "this is not a network namespace with loopback only; refusing to run"

mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
rm -rf "$OUT/suite" "$OUT/inspector"
rm -f "$OUT/runs.tsv" "$OUT/versions.tsv" "$OUT/environment.tsv" "$OUT/inspector.json" "$OUT/summary.json" "$OUT/report.md"
mkdir -p "$OUT/suite"
: > "$OUT/runs.tsv"
: > "$OUT/versions.tsv"

"$NODE" "$HERE/baseline.mjs" check || die "a baseline file breaks a rule"

server_pid=""
proxy_pid=""
stop() { # PID: ask a process to stop and wait for it; its exit status is left in $stopped
  kill -TERM "$1" 2> /dev/null || true
  stopped=0
  wait "$1" 2> /dev/null || stopped=$?
}
cleanup() {
  [ -z "$proxy_pid" ] || kill -TERM "$proxy_pid" 2> /dev/null || true
  [ -z "$server_pid" ] || kill -TERM "$server_pid" 2> /dev/null || true
}
trap cleanup EXIT
trap 'exit 2' INT TERM

port=18000
suite_run() { # SUBJECT KIND GROUP PROGRAM REVISION
  subject=$1 kind=$2 group=$3 program=$4 revision=$5
  dir=$OUT/suite/$subject/$revision
  mkdir -p "$dir/home"
  "$NODE" "$HERE/baseline.mjs" compose "$revision" "$kind" "$group" > "$dir/baseline.yml" ||
    die "no baseline for $subject at $revision"

  # A port pair of its own for each run, and a token that is used once. The token is written
  # to no file: the subject and the proxy get it in their environment.
  port=$((port + 2))
  server_port=$port
  proxy_port=$((port + 1))
  token=$(head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n')

  env -i PATH="$PATH" HOME="$dir/home" \
    TN_MCP_TRANSPORT=http TN_MCP_BIND="127.0.0.1:$server_port" TN_MCP_TOKEN="$token" \
    TN_MCP_RPS=100000 TN_MCP_BURST=100000 TN_MCP_DRAIN_SECONDS=2 \
    HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 ALL_PROXY=http://127.0.0.1:9 \
    RUST_LOG=warn "$program" > "$dir/server.log" 2>&1 &
  server_pid=$!
  TN_OC_TOKEN="$token" "$NODE" "$HERE/auth-proxy.mjs" "$proxy_port" "$server_port" > /dev/null 2> "$dir/proxy.log" &
  proxy_pid=$!

  state=not-started
  suite_exit=-
  # `/healthz` through the proxy: one answer shows that the subject and the proxy are up.
  if "$NODE" "$HERE/wait-ready.mjs" "http://127.0.0.1:$proxy_port/healthz"; then
    state=ran
    suite_exit=0
    case $revision in
      2025-11-25)
        timeout 900 "$NODE" "$CONFORMANCE" server --url "http://127.0.0.1:$proxy_port/mcp" \
          --spec-version 2025-11-25 --expected-failures "$dir/baseline.yml" -o "$dir/results" \
          > "$dir/suite.txt" 2>&1 || suite_exit=$?
        ;;
      *)
        timeout 900 "$NODE" "$CONFORMANCE" server --url "http://127.0.0.1:$proxy_port/mcp" \
          --expected-failures "$dir/baseline.yml" -o "$dir/results" \
          > "$dir/suite.txt" 2>&1 || suite_exit=$?
        ;;
    esac
  fi

  stop "$proxy_pid"
  proxy_pid=""
  stop "$server_pid"
  server_pid=""
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$subject" "$kind" "$group" "$revision" "$state" "$suite_exit" "$stopped" >> "$OUT/runs.tsv"
  echo "== $subject at $revision: $state, suite exit $suite_exit, subject exit $stopped"
}

subject_runs() { # SUBJECT KIND GROUP PROGRAM
  printf '%s\t%s\n' "$1" "$("$4" --version | cut -d ' ' -f 2)" >> "$OUT/versions.tsv"
  for revision in $REVISIONS; do
    suite_run "$1" "$2" "$3" "$4" "$revision"
  done
}

STARTED=$(date -u +%Y-%m-%dT%H:%M:%SZ)
# The arguments are spent; from here the positional parameters are the programs the
# Inspector is given.
while read -r name declared; do
  selected "$name" || continue
  # Nothing started in the loop may read the list the loop is reading.
  subject_runs "$name" program "$declared" "$PROGRAMS/$name" < /dev/null
  set -- "$@" "$PROGRAMS/$name"
done << EOF
$SUBJECTS
EOF
if selected "$FIXTURE_NAME"; then
  subject_runs "$FIXTURE_NAME" fixture without-resources "$FIXTURE"
fi

inspector_exit=not-run
if [ $# -gt 0 ]; then
  echo "== MCP Inspector command line, over stdio"
  inspector_exit=0
  "$NODE" "$HERE/inspector.mjs" "$OUT" "$@" || inspector_exit=$?
fi

{
  printf 'started_at\t%s\n' "$STARTED"
  printf 'finished_at\t%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'isolation\t%s\n' "$ISOLATION"
  printf 'node\t%s\n' "$("$NODE" --version)"
  printf 'programs\t%s\n' "$PROGRAMS"
  printf 'fixture\t%s\n' "$FIXTURE"
  printf 'inspector_exit\t%s\n' "$inspector_exit"
} > "$OUT/environment.tsv"

"$NODE" "$HERE/summarize.mjs" "$OUT"

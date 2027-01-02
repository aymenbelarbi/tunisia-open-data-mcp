#!/usr/bin/env bash
# Run, on this machine, the steps CI runs: every `run:` step of
# .github/workflows/ci.yml, docs-check.yml and security-scan.yml, job by job,
# under the workflow's own `env:`. This run is the gate of record: a change merges
# only when every step passes on the exact commit (docs/06-runbooks/local-gate.md).
#
# Why it reads the workflows instead of listing commands: a list here would be
# a third copy beside ci.yml and CONTRIBUTING.md, and the failure this exists
# to prevent is exactly a copy that stopped matching. On 2026-09-03 a documented
# gauntlet weaker than CI reported green on twelve commits that CI failed on
# three platforms; on 2026-11-27 a safety-guard step failed CI on a file that no
# local check had run it against. What runs here is what CI runs.
#
# The security scan's pinned installs become checks (an absent tool fails the step and
# prints the install command), and its cargo-deny action runs as `cargo deny`.
#
# What it cannot do: run the other two operating systems. The test job is a
# three-OS matrix and runs once here. `--bsd-tools` puts the BSD userland that
# macOS ships first on PATH: BWK awk (needs `original-awk`, packaged by Debian and
# Ubuntu) and a `wc` that pads its counts as BSD's does. Those are the two macOS
# differences that have failed this repository so far.
#
# Windows tests still need a runner, but Windows compilation does not. When the
# `x86_64-pc-windows-gnu` target and a MinGW C compiler are installed, the test job
# also compiles every target for Windows under CI's `RUSTFLAGS`. Code that is gated
# by platform compiles differently there: on 2026-12-08 a test module whose only test
# was Linux-only left `use super::*` unused, and `-D warnings` failed the Windows leg
# of main's CI after every local check had passed. Install with
#   rustup target add x86_64-pc-windows-gnu
#   apt-get install gcc-mingw-w64-x86-64     (aws-lc-sys builds C for the target)
#
# Usage:
#   scripts/ci-local.sh                 run every step, report each, exit 1 if any failed
#   scripts/ci-local.sh --job test      only the named job (repeatable)
#   scripts/ci-local.sh --list          print the steps that would run, and stop
#   scripts/ci-local.sh --bsd-tools     run under macOS's awk and wc
#   scripts/ci-local.sh --windows       fail, instead of skipping, when the Windows
#                                       compile cannot run here
#
# With the test job it also builds the release programs and holds them to
# tests/conformance/perf/release-budgets.json (size, start-up, tools/list, memory).
#
# Steps run to completion even after one fails, like `cargo test --no-fail-fast`:
# one failure must not hide the next.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# The newest cargo-deny that builds on the pinned toolchain (1.94): 0.22 asks for 1.95. The
# workflow's action brings its own. Raise it with the toolchain (#719).
DENY_PIN="0.21.0"
WORKFLOWS=(".github/workflows/ci.yml" ".github/workflows/docs-check.yml" ".github/workflows/security-scan.yml")

die() { printf 'ci-local: %s\n' "$*" >&2; exit 2; }

LIST=0
BWK=0
WINDOWS=0
JOBS=()
while [ $# -gt 0 ]; do
  case "$1" in
    --list) LIST=1 ;;
    --bsd-tools|--bwk-awk) BWK=1 ;;
    --windows) WINDOWS=1 ;;
    --job) shift; [ $# -gt 0 ] || die "--job needs a job id"; JOBS+=("$1") ;;
    -h|--help) sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option '$1' (see --help)" ;;
  esac
  shift
done

WORK="$(mktemp -d "${TMPDIR:-/tmp}/ci-local.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

# Split each workflow into one script per `run:` step.
#
# The parser knows the shapes these two files use and nothing more: a
# workflow-level `env:` of `KEY: value` pairs, jobs as two-space keys under
# `jobs:`, steps as `- ` items, and `run:` either on one line or as a `|`
# block. Steps with `uses:` are setup (checkout, toolchain, cache) and are
# skipped: this machine is the setup. It is written for POSIX awk, and the
# values it handles never pass through `-v`, so it behaves the same under the
# BWK awk macOS ships (AUD-02).
wfi=0
for wf in "${WORKFLOWS[@]}"; do
  wfi=$((wfi + 1))
  [ -f "$ROOT/$wf" ] || die "missing $wf"
  WF="$wf" WFI="$wfi" OUT="$WORK" Q="'" DENY_PIN="$DENY_PIN" awk '
    function flush_step() {
      end_deny()
      if (cmd != "") {
        n++
        file = sprintf("%s/%d-%03d.sh", ENVIRON["OUT"], ENVIRON["WFI"], n)
        print "# workflow: " ENVIRON["WF"] > file
        print "# job: " job > file
        print "# step: " (name != "" ? name : first_line(cmd)) > file
        print envs > file
        print cmd > file
        close(file)
      }
      cmd = ""; name = ""
    }
    # A step that is the cargo-deny action has no `run:`: its `with:` carries the
    # arguments. It becomes the command the action runs, so the verdict is the same.
    function end_deny() {
      if (deny && dcmd != "") {
        cmd = "command -v cargo-deny >/dev/null 2>&1 || { echo \"cargo-deny is not installed: cargo install cargo-deny --version " ENVIRON["DENY_PIN"] " --locked\" >&2; exit 1; }\necho \"$(cargo deny --version) (this script names " ENVIRON["DENY_PIN"] ")\"\ncargo deny " (mpath != "" ? "--manifest-path " mpath " " : "") dcmd
        name = "cargo deny " (mpath != "" ? "(" mpath ") " : "") dcmd
      }
      deny = 0; mpath = ""; dcmd = ""
    }
    function first_line(s,   i) { i = index(s, "\n"); return i ? substr(s, 1, i - 1) : s }
    function indent_of(s) { match(s, /^ */); return RLENGTH }
    function unquote(s,   q) {
      q = ENVIRON["Q"]
      gsub(/^[ \t]+|[ \t]+$/, "", s)
      if ((substr(s, 1, 1) == "\"" || substr(s, 1, 1) == q) && substr(s, length(s), 1) == substr(s, 1, 1)) s = substr(s, 2, length(s) - 2)
      return s
    }
    BEGIN { n = 0; deny = 0; mpath = ""; dcmd = ""; section = ""; envs = ""; job = ""; cmd = ""; name = ""; block = 0 }
    {
      line = $0
      if (block) {
        if (line ~ /^[ \t]*$/ || indent_of(line) > block_indent) {
          if (strip < 0 && line !~ /^[ \t]*$/) strip = indent_of(line)
          cmd = cmd (cmd == "" ? "" : "\n") substr(line, (strip < 0 ? 0 : strip) + 1)
          next
        }
        block = 0
      }
      if (line ~ /^[^ #]/) {
        flush_step()
        section = line; sub(/:.*/, "", section); job = ""
        next
      }
      if (section == "env" && line ~ /^  [A-Za-z_][A-Za-z0-9_]*:/) {
        key = line; sub(/^  /, "", key); sub(/:.*/, "", key)
        val = line; sub(/^[^:]*:/, "", val)
        envs = envs "export " key "=" ENVIRON["Q"] unquote(val) ENVIRON["Q"] "\n"
        next
      }
      if (section != "jobs") next
      if (line ~ /^  [A-Za-z0-9_-]+:[ \t]*$/) {
        flush_step()
        job = line; gsub(/[ :]/, "", job)
        next
      }
      if (line ~ /^      - /) { flush_step(); sub(/^      - /, "      ", line) }
      t = line; sub(/^ +/, "", t)
      if (t ~ /^name:/ && (indent_of(line) == 6 || indent_of(line) == 8)) { name = t; sub(/^name:[ \t]*/, "", name); next }
      if (t ~ /^uses:.*cargo-deny-action/) { deny = 1; next }
      if (deny && t ~ /^manifest-path:/) { mpath = t; sub(/^manifest-path:[ \t]*/, "", mpath); next }
      if (deny && t ~ /^command:/) { dcmd = t; sub(/^command:[ \t]*/, "", dcmd); next }
      if (t ~ /^run:[ \t]*\|[ \t]*$/) { block = 1; block_indent = indent_of(line); strip = -1; cmd = ""; next }
      if (t ~ /^run:/) { cmd = t; sub(/^run:[ \t]*/, "", cmd); next }
    }
    END { flush_step() }
  ' "$ROOT/$wf" || die "could not parse $wf"
done

shopt -s nullglob
STEPS=("$WORK"/*.sh)
[ ${#STEPS[@]} -ge 5 ] || die "parsed only ${#STEPS[@]} steps out of ${WORKFLOWS[*]}: the parse is broken, and a runner that runs nothing passes everything"

field() { sed -n "s/^# $1: //p" "$2" | head -n 1; }

selected=()
for step in "${STEPS[@]}"; do
  job="$(field job "$step")"
  if [ ${#JOBS[@]} -gt 0 ]; then
    keep=0
    for want in "${JOBS[@]}"; do [ "$want" = "$job" ] && keep=1; done
    [ $keep -eq 1 ] || continue
  fi
  selected+=("$step")
done
[ ${#selected[@]} -gt 0 ] || die "no step matched --job ${JOBS[*]}"

if [ $LIST -eq 1 ]; then
  for step in "${selected[@]}"; do
    printf '%s\t%s\t%s\n' "$(field workflow "$step")" "$(field job "$step")" "$(field step "$step")"
    sed '1,3d' "$step" | grep -v '^export ' | sed '/^$/d; s/^/    /'
  done
  exit 0
fi

if [ $BWK -eq 1 ]; then
  bwk="$(command -v original-awk || true)"
  realwc="$(command -v wc || true)"
  if [ -n "$bwk" ] && [ -n "$realwc" ]; then
    mkdir -p "$WORK/bsd"
    ln -s "$bwk" "$WORK/bsd/awk"
    # BSD wc pads each count to eight columns.
    printf '#!/bin/sh\n%s "$@" | %s %s\n' "'$realwc'" "'$bwk'" \
      "'{ printf \"%8s\", \$1; for (i = 2; i <= NF; i++) printf \" %s\", \$i; print \"\" }'" \
      > "$WORK/bsd/wc"
    chmod +x "$WORK/bsd/wc"
    export PATH="$WORK/bsd:$PATH"
    echo "ci-local: awk is $bwk (BWK) and wc pads its counts, as on macOS"
  elif [ "$(uname -s)" = "Darwin" ]; then
    echo "ci-local: on macOS the system awk and wc already are the BSD ones"
  else
    die "--bsd-tools needs original-awk (apt-get install original-awk)"
  fi
fi

cd "$ROOT" || die "cannot enter $ROOT"

# A workflow step that installs a pinned tool (`cargo install <crate> --version <v>`)
# is a check here, not an install: this machine is the setup, and a gate that compiles
# its scanners on every run is one nobody runs. An absent tool fails the step and says
# what to type. A tool at another version than the pin passes and says so, because the
# pin protects an unreproducible green run on a runner, and the version that ran is
# printed below for the pull request to record.
preflight_install() {
  local crate version sub found
  crate="$(sed -n 's/.*cargo install \([a-z0-9_-]*\) --version \([0-9.]*\).*/\1/p' "$1" | head -n 1)"
  version="$(sed -n 's/.*cargo install \([a-z0-9_-]*\) --version \([0-9.]*\).*/\2/p' "$1" | head -n 1)"
  [ -n "$crate" ] || { echo "ci-local: cannot read the tool this install step names" >&2; return 1; }
  sub="${crate#cargo-}"
  if ! found="$(cargo "$sub" --version 2>/dev/null | head -n 1)" || [ -z "$found" ]; then
    echo "$crate is not installed. Install it with: cargo install $crate --version $version --locked" >&2
    return 1
  fi
  echo "$crate: $found (the workflow pins $version)"
  case "$found" in
    *"$version"*) ;;
    *) echo "note: a different version than the pin; record it in the pull request" ;;
  esac
}

run_step() {
  # The workflows' own output files, kept out of the way of a real runner's.
  export GITHUB_OUTPUT="$WORK/github-output" GITHUB_STEP_SUMMARY="$WORK/github-summary"
  case "$(field step "$1")" in
    "Install "*) preflight_install "$1" ;;
    *) bash -e "$1" ;;
  esac
}

failed=()
for step in "${selected[@]}"; do
  label="$(field job "$step") / $(field step "$step")"
  printf '\n==> %s\n' "$label"
  start=$(date +%s)
  if run_step "$step"; then
    printf '<== PASS  %s (%ss)\n' "$label" "$(( $(date +%s) - start ))"
  else
    printf '<== FAIL  %s (%ss)\n' "$label" "$(( $(date +%s) - start ))"
    failed+=("$label")
  fi
done

# The Windows compile belongs to the test job: it runs whenever that job does.
ran=${#selected[@]}
windows_note="the Windows tests themselves"
wants_test=1
if [ ${#JOBS[@]} -gt 0 ]; then
  wants_test=0
  for want in "${JOBS[@]}"; do [ "$want" = "test" ] && wants_test=1; done
fi
if [ $wants_test -eq 1 ]; then
  win_target=x86_64-pc-windows-gnu
  missing=""
  grep -qx "$win_target" <<<"$(rustup target list --installed 2>/dev/null)" || missing="the $win_target target (rustup target add $win_target)"
  command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1 || missing="${missing:+$missing and }a MinGW C compiler (apt-get install gcc-mingw-w64-x86-64)"
  if [ -z "$missing" ]; then
    label="test / compile every target for Windows"
    printf '\n==> %s\n' "$label"
    start=$(date +%s)
    ran=$((ran + 1))
    # CI's workflow-level env carries RUSTFLAGS; a cross target keeps it off build
    # scripts and proc macros, so the host artefacts are not rebuilt.
    if RUSTFLAGS="-D warnings" cargo check --quiet --target "$win_target" --workspace --all-targets; then
      printf '<== PASS  %s (%ss)\n' "$label" "$(( $(date +%s) - start ))"
    else
      printf '<== FAIL  %s (%ss)\n' "$label" "$(( $(date +%s) - start ))"
      failed+=("$label")
    fi
  elif [ $WINDOWS -eq 1 ]; then
    failed+=("test / compile every target for Windows: needs $missing")
  else
    windows_note="the Windows compile (needs $missing; --windows makes that a failure) and the Windows tests"
  fi
fi

# The release programs as a client runs them: size, start-up to the `initialize` answer,
# `tools/list` time and bytes, peak memory, and nothing but protocol on standard output,
# against tests/conformance/perf/release-budgets.json (#457). It needs the release build,
# which no workflow step makes, so it runs here with the test job.
if [ $wants_test -eq 1 ] && [ $LIST -eq 0 ]; then
  label="test / the release programs stay within their budgets"
  printf '\n==> %s\n' "$label"
  start=$(date +%s)
  ran=$((ran + 1))
  bin_dir="${CARGO_TARGET_DIR:-$ROOT/target}/release"
  if cargo build --release --locked --quiet \
    && TN_RELEASE_BIN_DIR="$bin_dir" cargo test --locked --quiet -p tn-conformance \
      --test release_programs -- --ignored --nocapture; then
    printf '<== PASS  %s (%ss)\n' "$label" "$(( $(date +%s) - start ))"
  else
    printf '<== FAIL  %s (%ss)\n' "$label" "$(( $(date +%s) - start ))"
    failed+=("$label")
  fi
fi

printf '\nci-local: %d of %d steps passed.\n' "$(( ran - ${#failed[@]} ))" "$ran"
if [ ${#failed[@]} -gt 0 ]; then
  printf '  FAIL  %s\n' "${failed[@]}"
  exit 1
fi
echo "Not covered here: the macOS test leg (see --bsd-tools), $windows_note, and anything that needs a runner's secrets."

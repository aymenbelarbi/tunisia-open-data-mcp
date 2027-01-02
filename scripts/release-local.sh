#!/usr/bin/env bash
#
# Build, check and package a release on this machine. Publishes nothing.
#
#   ./scripts/release-local.sh <version> [outdir]
#   ./scripts/release-local.sh 1.0.0 dist/release-1.0.0
#   ./scripts/release-local.sh 1.0.0 /tmp/try --skip-gate --targets x86_64-unknown-linux-gnu
#
# Why it exists: GitHub Actions is not counted on (owner decision of 2026-12-13, #345), so
# `release.yml` is not the route of record. This is. The steps, in order, each stopping the
# run when it fails:
#
#   1. the working tree is clean (a release is of a commit, not of a tree plus edits);
#   2. the version is the workspace version and has changelog notes (check-release-tag.sh), and
#      every change to the tool contract since the previous release has its Breaking or
#      Deprecated entry (check-contract-change.sh);
#   3. ./scripts/ci-local.sh passes, every step, the security scan included;
#   4. each supported target is built with `--locked` by package-release.sh;
#   5. each built server binary is smoke-tested: it starts, answers `initialize` and
#      `tools/list` over stdio, and exits when its input closes; `tn-opendata-mcp` is also
#      asked one call with no network, which must be refused in seconds; the six servers are then
#      packed as MCP Bundles from those same binaries (package-mcpb.sh), where npx is
#      installed;
#   6. SHA256SUMS is written over the archives and bundles that passed;
#      (6b: a registry server.json per bundled program, validated offline: make-server-json.py);
#   7. a software bill of materials for the commit is written;
#   8. the release notes for the version are written from CHANGELOG.md, in a size a release
#      page takes (write-release-notes.sh);
#   9. release-manifest.txt records the commit, the gate, and which targets were built and
#      which were not, with the reason.
#
# It never pushes, tags, uploads or calls GitHub. Publishing is a separate, explicit step:
# docs/06-runbooks/release-local.md.
#
# The Linux ARM target is built with cargo-zigbuild and a zig when both are found, and its
# programs are run under qemu-aarch64 where that exists; without the tools the manifest and
# the terminal say that no ARM archive was built (docs/06-runbooks/release-local.md).
#
# A target that cannot be built here (no C toolchain for it, no rustup target) is recorded as
# NOT BUILT with the reason and is not in the release. A binary that cannot run on this host
# (another architecture) is not smoke-tested, so its archive is dropped rather than shipped
# unverified. Neither is hidden: both are in the manifest and in the last lines of output.
#
# `--skip-gate` and `--targets` are for rehearsals. Either one makes the manifest say
# `releasable: no`, and the script says so; a release is cut from a run without them.
#
# The smoke test starts each server, and a server's startup checks its portals. So it runs
# with no network at all (`unshare -rn`), or, where that is unavailable, behind a proxy
# address that refuses every connection. A release run never contacts a portal.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEFAULT_TARGETS=(x86_64-unknown-linux-musl aarch64-unknown-linux-musl)
# Built when cargo-zigbuild and a zig are found (scripts/zig-tools.sh) and attached when it
# can then be run here (qemu-aarch64 or an ARM host); recorded as not provided, without
# making the run unreleasable, when it cannot (a plain x86_64 host cannot run ARM binaries).
OPTIONAL_TARGETS=(aarch64-unknown-linux-musl)
CYCLONEDX_VERSION="0.5.9"
# The servers packed as one-file bundles. The four single-portal programs are for debugging
# a portal and get none.
BUNDLE_PROGRAMS=(tn-opendata-mcp tn-ins-mcp tn-environnement-mcp tn-interieur-mcp tn-publications-mcp tn-geo-mcp)

# shellcheck source=zig-tools.sh
. "$ROOT/scripts/zig-tools.sh"

die() { printf 'release-local: %s\n' "$*" >&2; exit 2; }

SKIP_GATE=0
TARGETS=()
CUSTOM_TARGETS=0
POSITIONAL=()
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-gate) SKIP_GATE=1 ;;
    --targets) shift; [ $# -gt 0 ] || die "--targets needs a comma-separated list"
      IFS=, read -r -a TARGETS <<< "$1"; CUSTOM_TARGETS=1 ;;
    -h|--help) sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) die "unknown option '$1' (see --help)" ;;
    *) POSITIONAL+=("$1") ;;
  esac
  shift
done
[ ${#POSITIONAL[@]} -ge 1 ] && [ ${#POSITIONAL[@]} -le 2 ] || die "usage: release-local.sh <version> [outdir] [--skip-gate] [--targets a,b]"
VERSION="${POSITIONAL[0]}"
[ ${#TARGETS[@]} -gt 0 ] || TARGETS=("${DEFAULT_TARGETS[@]}")
OUT="${POSITIONAL[1]:-$ROOT/dist/release-$VERSION}"

cd "$ROOT" || die "cannot enter $ROOT"

# 1. A clean tree. Untracked files count: a release of a commit must not depend on a file
#    the commit does not hold.
if [ -n "$(git status --porcelain)" ]; then
  git status --short >&2
  die "the working tree is not clean; commit or remove the changes above first"
fi
COMMIT="$(git rev-parse HEAD)" || die "not a git repository"

# 2. The version and its notes. Plain mode, as release.yml's verify job runs it: this also
#    refuses a version whose tag already exists.
TAG_MESSAGE="$("$ROOT/scripts/check-release-tag.sh" "$VERSION")" || die "check-release-tag.sh refused $VERSION"
echo "==> Version $VERSION: $TAG_MESSAGE"

# The contract against the previous release. A comparison that could not be made (the first
# release, or a clone without the previous release's commit) is not a failure, and is not hidden:
# it is printed and written in the manifest.
CONTRACT_LINE="compared with the previous release; every change has its changelog entry"
CONTRACT_OUT="$("$ROOT/scripts/check-contract-change.sh" --release "$VERSION" 2>&1)"
CONTRACT_RC=$?
printf '%s\n' "$CONTRACT_OUT"
case "$CONTRACT_RC" in
  0) ;;
  3) CONTRACT_LINE="NOT COMPARED (no previous release to compare with): $(printf '%s\n' "$CONTRACT_OUT" | sed -n 's/^check-contract-change: SKIPPED: //p' | head -n 1)" ;;
  *) die "check-contract-change.sh failed: a change to the tool contract has no changelog entry (see above)" ;;
esac

if [ -e "$OUT" ] && [ -n "$(ls -A "$OUT" 2>/dev/null)" ]; then
  die "$OUT already holds files; a release folder is never reused"
fi
mkdir -p "$OUT/archives" || die "cannot create $OUT"
OUT="$(cd "$OUT" && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/release-local.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

# 3. The gate.
GATE="SKIPPED (--skip-gate)"
if [ $SKIP_GATE -eq 0 ]; then
  echo "==> ci-local.sh"
  if "$ROOT/scripts/ci-local.sh"; then
    GATE="PASSED on $COMMIT"
  else
    die "ci-local.sh failed; nothing was built"
  fi
else
  echo "==> ci-local.sh SKIPPED: this run cannot be released"
fi

# Tools the later steps need, named with the command that installs them.
command -v sha256sum >/dev/null 2>&1 || command -v shasum >/dev/null 2>&1 || die "sha256sum is needed"
cargo cyclonedx --version >/dev/null 2>&1 \
  || die "cargo-cyclonedx is not installed: cargo install cargo-cyclonedx --version $CYCLONEDX_VERSION --locked"

# How the smoke test is kept off the network.
if unshare -rn true 2>/dev/null; then
  NAMESPACE=1
  ISOLATION="a network namespace with no network (unshare -rn)"
  isolate() { unshare -rn "$@"; }
else
  NAMESPACE=0
  ISOLATION="a proxy address that refuses every connection (no network namespace here)"
  isolate() {
    HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 ALL_PROXY=http://127.0.0.1:9 \
      http_proxy=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 all_proxy=http://127.0.0.1:9 "$@"
  }
fi

INIT='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"release-smoke","version":"0"}}}'
INITIALIZED='{"jsonrpc":"2.0","method":"notifications/initialized"}'
LIST='{"jsonrpc":"2.0","id":2,"method":"tools/list"}'

# Start one binary, speak MCP to it over stdio, close its input, and require a clean exit.
# Prints the reason on stderr and returns 1 on failure, 3 when the binary cannot run here.
smoke_one() {
  local bin="$1" out="$WORK/smoke.out" err="$WORK/smoke.err" rc runner=()
  [ -z "${2:-}" ] || runner=("$2")
  { printf '%s\n%s\n%s\n' "$INIT" "$INITIALIZED" "$LIST"; sleep 2; } \
    | isolate timeout 60 ${runner[@]+"${runner[@]}"} "$bin" > "$out" 2> "$err"
  rc=${PIPESTATUS[1]}
  if [ "$rc" -eq 126 ] || grep -q "Exec format error" "$err"; then
    echo "cannot run on this host (another architecture or no loader)" >&2
    return 3
  fi
  if [ "$rc" -ne 0 ]; then
    echo "exited with status $rc, not 0 (124 means it did not exit when its input closed)" >&2
    tail -n 3 "$err" >&2
    return 1
  fi
  grep -q '"id":1,"result":{.*"serverInfo"' "$out" || { echo "no initialize result" >&2; return 1; }
  grep -q '"id":2,"result":{"tools":\[{' "$out" || { echo "tools/list returned no tools" >&2; return 1; }
  return 0
}

# With no network a call must be refused in seconds. A static program once waited ten for
# its resolver's timeouts (#518), and a program whose input ended once dropped a call that
# took more than five (#520): the request here is followed at once by the end of input, so
# an answer that arrives at all shows the second, and its time shows the first.
#
# Only a network namespace shows it. The program must look a portal's name up with no
# route to a name server, so the proxy variables of this machine are taken away as well:
# behind a proxy a program asks the proxy and looks nothing up. Prints the seconds taken.
SEARCH='{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":{"query":"eau"}}}'
OFFLINE_CALL_SECONDS=8
OFFLINE_CALLS=()
offline_call() {
  local bin="$1" out="$WORK/offline.out" began took runner=()
  [ -z "${2:-}" ] || runner=("$2")
  began=$(date +%s)
  printf '%s\n%s\n%s\n' "$INIT" "$INITIALIZED" "$SEARCH" \
    | unshare -rn env -u HTTP_PROXY -u HTTPS_PROXY -u ALL_PROXY -u http_proxy -u https_proxy -u all_proxy \
        timeout 60 ${runner[@]+"${runner[@]}"} "$bin" > "$out" 2>/dev/null || true
  took=$(( $(date +%s) - began ))
  grep -q '"id":3' "$out" || { echo "a call made with no network got no answer" >&2; return 1; }
  [ "$took" -le "$OFFLINE_CALL_SECONDS" ] \
    || { echo "a call made with no network took $took s, over $OFFLINE_CALL_SECONDS" >&2; return 1; }
  echo "$took"
}

# Pack the servers of one smoke-tested target as MCP Bundles, beside its archive. A bundle
# is an extra: without npx, or for a target with no bundle platform, none is packed, the
# manifest says why, and the run stays releasable. package-mcpb.sh starts each program
# again from the unpacked bundle, with no network.
BUNDLES=()
BUNDLES_NOT_BUILT=()
bundle_target() {
  local target="$1" unpack="$2" platform arch program bin name
  case "$target" in
    x86_64-*-linux-*) platform=linux ;;
    # The ARM programs are in the archive. No bundle is packed from them: say so here, in
    # words, and do not start a packer that would have to run them.
    *-linux-*) BUNDLES_NOT_BUILT+=("$target: no bundle is packed for this target; the Linux bundles are for Intel and AMD processors (docs/04-ops-reference/BUNDLES.md)"); return 0 ;;
    *-apple-darwin) platform=darwin ;;
    *) BUNDLES_NOT_BUILT+=("$target: bundles are packed for Linux and macOS targets only"); return 0 ;;
  esac
  arch="${target%%-*}"
  if [ -z "${MCPB_CLI:-}" ] && ! command -v npx >/dev/null 2>&1; then
    BUNDLES_NOT_BUILT+=("$target: npx is not installed (it comes with Node.js), so no bundle was packed")
    return 0
  fi
  for program in "${BUNDLE_PROGRAMS[@]}"; do
    name="$program-$VERSION-$platform-$arch.mcpb"
    bin="$(find "$unpack" -type f -name "$program" | head -n 1)"
    if [ -n "$bin" ] && MCPB_PLATFORM="$platform" MCPB_ARCH="$arch" \
        "$ROOT/scripts/package-mcpb.sh" "$program" "$VERSION" "$bin" "$OUT/archives" > "$WORK/bundle-$program.log" 2>&1; then
      BUNDLES+=("$name")
      echo "    bundle ok: $name"
    else
      rm -f "$OUT/archives/$name" "$OUT/archives/$name.sha256"
      BUNDLES_NOT_BUILT+=("$name: $(tail -n 1 "$WORK/bundle-$program.log" 2>/dev/null | cut -c1-160)")
    fi
  done
}

# A user-mode qemu runs the ARM programs on an x86_64 host. Installed here with
# `apt-get install -y qemu-user-static`; the route does not install it.
find_qemu_aarch64() { command -v qemu-aarch64-static 2>/dev/null || command -v qemu-aarch64 2>/dev/null; }

BUILT=()
NOT_BUILT=()
OPTIONAL_MISSED=0
is_optional() { local t; for t in "${OPTIONAL_TARGETS[@]}"; do [ "$t" = "$1" ] && return 0; done; return 1; }
# Record a target as not provided; one that is optional does not make the run unreleasable.
miss() {
  NOT_BUILT+=("$2")
  if is_optional "$1" && [ $CUSTOM_TARGETS -eq 0 ]; then OPTIONAL_MISSED=$((OPTIONAL_MISSED + 1)); fi
}
for target in "${TARGETS[@]}"; do
  echo "==> $target"
  log="$WORK/build-$target.log"
  if ! grep -qx "$target" <<<"$(rustup target list --installed 2>/dev/null)"; then
    miss "$target" "$target: the rustup target is not installed (rustup target add $target)"
    continue
  fi
  if needs_zig_build "$target" && ! zig_tools_check; then
    # Said in plain words, here and in the manifest: never a silent skip.
    miss "$target" "$target: NO ARM ARCHIVE WAS BUILT: $ZIG_TOOLS_MISSING not found (see 'The Linux ARM archive' in docs/06-runbooks/release-local.md)"
    echo "release-local: no ARM archive was built: $ZIG_TOOLS_MISSING not found; the run goes on without it"
    continue
  fi
  if ! "$ROOT/scripts/package-release.sh" "$target" "$VERSION" "$OUT/archives" > "$log" 2>&1; then
    reason="$(grep -m1 -E 'ToolNotFound|failed to find tool|linker .* not found|error: ' "$log" | sed 's/^warning: //' | cut -c1-200)"
    miss "$target" "$target: the build failed (${reason:-see the build log})"
    tail -n 5 "$log"
    continue
  fi
  archive="$OUT/archives/tunisia-open-data-mcp-$VERSION-$target.tar.gz"
  [ -f "$archive" ] || { miss "$target" "$target: no archive was produced"; continue; }

  # Smoke-test the binaries as they sit in the archive, not as they sit in target/.
  unpack="$WORK/unpack-$target"
  rm -rf "$unpack"; mkdir -p "$unpack"
  tar --extract --gzip --file "$archive" --directory "$unpack"
  verdict=ok; detail=""
  count=0
  runner=""; how="started"
  if needs_zig_build "$target"; then
    runner="$(find_qemu_aarch64 || true)"
    [ -z "$runner" ] || how="started under $(basename "$runner")"
  fi
  for bin in "$unpack"/*/tn-*-mcp; do
    [ -f "$bin" ] || continue
    count=$((count + 1))
    # An ARM program on a machine with no qemu is not started: the kernel may hand a file it
    # cannot run to the shell, which fails in a way that looks like a defect.
    if needs_zig_build "$target" && [ -z "$runner" ]; then
      verdict=foreign; detail="no qemu-aarch64 here"; break
    fi
    if reason="$(smoke_one "$bin" "$runner" 2>&1 >/dev/null)"; then
      echo "    smoke ok: $(basename "$bin")"
      if [ "$(basename "$bin")" = tn-opendata-mcp ]; then
        if [ $NAMESPACE -eq 0 ]; then
          # Said in plain words, here and in the manifest: never a silent skip.
          echo "    call with no network NOT MADE: no network namespace here"
          OFFLINE_CALLS+=("$target: not made, no network namespace here")
        elif took="$(offline_call "$bin" "$runner" 2>"$WORK/offline.err")"; then
          echo "    call with no network answered in $took s: $(basename "$bin")"
          OFFLINE_CALLS+=("$target: answered in $took s")
        else
          OFFLINE_CALLS+=("$target: FAILED, $(cat "$WORK/offline.err")")
          verdict=fail; detail="$(basename "$bin"): $(cat "$WORK/offline.err")"
          break
        fi
      fi
    else
      status=$?
      verdict=fail; detail="$(basename "$bin"): $reason"
      [ $status -eq 3 ] && verdict=foreign
      break
    fi
  done
  [ $count -gt 0 ] || { verdict=fail; detail="no server binary in the archive"; }
  case "$verdict" in
    ok) BUILT+=("$target ($count binaries, each $how, answered initialize and tools/list and exited)")
      bundle_target "$target" "$unpack" ;;
    foreign)
      rm -f "$archive" "$archive.sha256"
      if needs_zig_build "$target" && [ -z "$runner" ]; then
        detail="the ARM programs were built and NOT RUN: no qemu-aarch64 here (apt-get install -y qemu-user-static)"
      fi
      miss "$target" "$target: built, but not smoke-tested ($detail), so its archive is not part of the release" ;;
    *)
      rm -f "$archive" "$archive.sha256"
      # A binary that could run and did not work is a defect, optional target or not.
      NOT_BUILT+=("$target: built, but failed the smoke test ($detail); its archive was removed") ;;
  esac
done

# 6. SHA256SUMS over what passed, bundles included. Verified from the folder it will be
#    downloaded into.
if [ ${#BUILT[@]} -gt 0 ]; then
  (
    cd "$OUT/archives" || exit 1
    cat ./*.sha256 > SHA256SUMS
    if command -v sha256sum >/dev/null 2>&1; then sha256sum -c SHA256SUMS; else shasum -a 256 -c SHA256SUMS; fi
  ) || die "SHA256SUMS does not verify"
fi

# 6b. The MCP Registry server.json of each program that has a bundle, made from the bundle
#     manifest and the bundle checksums, and validated offline against the registry's schema
#     kept in the repository. Listing in the registry is the owner's step, after the release is
#     public (docs/04-ops-reference/BUNDLES.md); nothing is sent anywhere here.
SERVER_JSONS=()
SERVER_JSONS_NOT_WRITTEN=()
if [ ${#BUNDLES[@]} -gt 0 ]; then
  echo "==> server.json"
  for program in "${BUNDLE_PROGRAMS[@]}"; do
    ls "$OUT/archives/$program-$VERSION-"*.mcpb >/dev/null 2>&1 || continue
    if line="$(python3 "$ROOT/scripts/make-server-json.py" "$program" "$VERSION" "$OUT/archives" "$OUT/server-json/$program/server.json" 2>&1)"; then
      SERVER_JSONS+=("server-json/$program/server.json: $(printf '%s' "$line" | sed 's/.*validated by //; s/)$//')")
      echo "    $line"
    else
      SERVER_JSONS_NOT_WRITTEN+=("$program: $(printf '%s' "$line" | head -n 2 | tr '\n' ' ' | cut -c1-200)")
    fi
  done
fi

# 7. The bill of materials for this commit: one per workspace member, merged into one that
#    covers every shipped binary (merge-sbom.sh explains why one member is not enough).
echo "==> SBOM"
cargo cyclonedx --all --format json || die "cargo cyclonedx failed"
mkdir -p "$OUT/sbom"
find . -name '*.cdx.json' -not -path './sbom/*' -not -path './dist/*' -not -path './target/*' \
  -exec cp {} "$OUT/sbom/" \;
"$ROOT/scripts/merge-sbom.sh" "$OUT/sbom" "$OUT/sbom/workspace.cdx.json" || die "merge-sbom.sh failed"

# 8. The release notes: the file for the release page (short when the changelog section is
#    over the page limit) and, then, the full section as a second file.
"$ROOT/scripts/write-release-notes.sh" "$VERSION" "$OUT" "$COMMIT" || die "could not write the release notes"
if [ -f "$OUT/release-notes-full.md" ]; then
  NOTES_LINE="release-notes.md ($(wc -m < "$OUT/release-notes.md" | tr -d ' ') characters, short); the full notes are release-notes-full.md, attach it as a file"
else
  NOTES_LINE="release-notes.md ($(wc -m < "$OUT/release-notes.md" | tr -d ' ') characters, the full section)"
fi

# 9. The manifest: the one file that says what this run was.
RELEASABLE=yes
REASONS=()
[ $SKIP_GATE -eq 0 ] || { RELEASABLE=no; REASONS+=("the gate was skipped"); }
[ $CUSTOM_TARGETS -eq 0 ] || { RELEASABLE=no; REASONS+=("the target list was overridden"); }
required_missed=$(( ${#NOT_BUILT[@]} - OPTIONAL_MISSED ))
[ $required_missed -le 0 ] || { RELEASABLE=no; REASONS+=("$required_missed required target(s) not built or not verified"); }
[ ${#BUILT[@]} -gt 0 ] || { RELEASABLE=no; REASONS+=("no archive passed"); }
{
  echo "version: $VERSION"
  echo "commit: $COMMIT"
  echo "built: $(date -u +%Y-%m-%dT%H:%M:%SZ) on $(uname -sm)"
  echo "gate: $GATE"
  echo "tool contract: $CONTRACT_LINE"
  echo "smoke test isolation: $ISOLATION"
  echo "one call with no network (tn-opendata-mcp, at most $OFFLINE_CALL_SECONDS s): $(
    [ ${#OFFLINE_CALLS[@]} -gt 0 ] && { IFS=';'; echo "${OFFLINE_CALLS[*]}" | sed 's/;/; /g'; } || echo "not reached: no target got as far as the call")"
  echo "release page notes: $NOTES_LINE"
  echo "releasable: $RELEASABLE${REASONS:+ ($(IFS=';'; echo "${REASONS[*]}" | sed 's/;/; /g'))}"
  echo "built and smoke-tested:"
  [ ${#BUILT[@]} -gt 0 ] && printf '  %s\n' "${BUILT[@]}" || echo "  none"
  echo "not built:"
  [ ${#NOT_BUILT[@]} -gt 0 ] && printf '  %s\n' "${NOT_BUILT[@]}" || echo "  none"
  echo "bundles (one file per server, not signed):"
  [ ${#BUNDLES[@]} -gt 0 ] && printf '  %s\n' "${BUNDLES[@]}" || echo "  none"
  if [ ${#BUNDLES_NOT_BUILT[@]} -gt 0 ]; then
    echo "bundles not packed:"
    printf '  %s\n' "${BUNDLES_NOT_BUILT[@]}"
  fi
  echo "MCP Registry server.json (made and validated here, not submitted):"
  [ ${#SERVER_JSONS[@]} -gt 0 ] && printf '  %s\n' "${SERVER_JSONS[@]}" || echo "  none"
  if [ ${#SERVER_JSONS_NOT_WRITTEN[@]} -gt 0 ]; then
    echo "server.json not written:"
    printf '  %s\n' "${SERVER_JSONS_NOT_WRITTEN[@]}"
  fi
  echo "not provided by this route: listing in the MCP Registry, build-provenance attestations, a container image, signed bundles, bundles for macOS and Windows"
} > "$OUT/release-manifest.txt"

printf '\n'
cat "$OUT/release-manifest.txt"
printf '\nrelease-local: wrote %s (nothing was pushed, tagged or uploaded)\n' "$OUT"
if [ "$RELEASABLE" != "yes" ]; then
  echo "release-local: this run is NOT releasable (see the manifest)"
  # A rehearsal asked for by a flag is a success; a real run that came out short is not.
  [ $SKIP_GATE -eq 1 ] || [ $CUSTOM_TARGETS -eq 1 ] || exit 1
fi
exit 0

#!/usr/bin/env bash
# Pack one server as an MCP Bundle (.mcpb): one file an assistant can install.
#
#   ./scripts/package-mcpb.sh <program> <version> <binary> <outdir>
#   ./scripts/package-mcpb.sh tn-opendata-mcp 1.0.0 target/release/tn-opendata-mcp dist
#
# A bundle is a zip archive holding the program and a manifest that tells the assistant how
# to start it. This script:
#
#   1. starts <binary> with no network and asks it for its tools;
#   2. fills scripts/mcpb/<program>.json with the version, the platform and those tools;
#   3. checks the manifest with the official tool (`mcpb validate`) and packs the bundle;
#   4. unpacks the bundle and starts the program from the unpacked copy, as an assistant
#      does: it must be executable, answer `initialize` and `tools/list`, list exactly the
#      tools the manifest names, and exit when its input closes.
#
# Writes <outdir>/<program>-<version>-<platform>-<arch>.mcpb and a .sha256 beside it.
#
# A bundle holds one program for one operating system and one processor, the ones of
# <binary>. The platform and the processor are those of this machine unless MCPB_PLATFORM
# (linux, darwin or win32) and MCPB_ARCH say otherwise.
#
# Needs python3 and npx (it comes with Node.js; version 22 was used). npx fetches the packaging tool at the pinned
# version below on first use, which needs the npm registry; set MCPB_CLI to a command that
# is already installed to run without a network.
#
# The bundle is not signed. `mcpb sign` needs a certificate, and that is the maintainer's.
set -euo pipefail

# The official packaging tool, pinned. Raise it on purpose, then run this script once.
MCPB_CLI_VERSION="2.1.2"

die() { printf 'package-mcpb: %s\n' "$*" >&2; exit 2; }

[ $# -eq 4 ] || die "usage: package-mcpb.sh <program> <version> <binary> <outdir>"
PROGRAM="$1"; VERSION="$2"; BINARY="$3"; OUT="$4"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TEMPLATE="$ROOT/scripts/mcpb/$PROGRAM.json"
ICON="$ROOT/scripts/mcpb/icon.png"

[ -f "$TEMPLATE" ] || die "no manifest for $PROGRAM (expected $TEMPLATE)"
[ -f "$BINARY" ] || die "$BINARY does not exist; build it first"
[ -x "$BINARY" ] || die "$BINARY is not executable"
grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' <<<"$VERSION" || die "$VERSION is not a version such as 1.0.0"
command -v python3 >/dev/null 2>&1 || die "python3 is needed"
if [ -n "${MCPB_CLI:-}" ]; then
  read -r -a MCPB <<< "$MCPB_CLI"
else
  command -v npx >/dev/null 2>&1 || die "npx is needed (it comes with Node.js), or set MCPB_CLI"
  MCPB=(npx --yes "@anthropic-ai/mcpb@$MCPB_CLI_VERSION")
fi

case "${MCPB_PLATFORM:-$(uname -s)}" in
  linux|Linux) PLATFORM=linux ;;
  darwin|Darwin) PLATFORM=darwin ;;
  win32|MINGW*|MSYS*|CYGWIN*) PLATFORM=win32 ;;
  *) die "unknown platform; set MCPB_PLATFORM to linux, darwin or win32" ;;
esac
ARCH="${MCPB_ARCH:-$(uname -m)}"
case "$ARCH" in arm64) ARCH=aarch64 ;; amd64) ARCH=x86_64 ;; esac
EXE=""; [ "$PLATFORM" = win32 ] && EXE=".exe"

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
BUNDLE="$OUT/$PROGRAM-$VERSION-$PLATFORM-$ARCH.mcpb"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/package-mcpb.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

# How the program is kept off the network while it is asked for its tools: a server's
# startup checks its portals, and a packaging step must not contact them.
if unshare -rn true 2>/dev/null; then
  isolate() { unshare -rn "$@"; }
else
  isolate() {
    HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 ALL_PROXY=http://127.0.0.1:9 \
      http_proxy=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 all_proxy=http://127.0.0.1:9 "$@"
  }
fi

INIT='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"package-mcpb","version":"0"}}}'
INITIALIZED='{"jsonrpc":"2.0","method":"notifications/initialized"}'
LIST='{"jsonrpc":"2.0","id":2,"method":"tools/list"}'

# Start a program, speak MCP to it over stdio, close its input and require a clean exit.
# Writes what it answered to the file named by the second argument.
ask_for_tools() {
  local command="$1" answers="$2" rc
  # `set -e` would end the script at a failing pipeline, before the message below is
  # written, so it is off for these two lines.
  set +e
  { printf '%s\n%s\n%s\n' "$INIT" "$INITIALIZED" "$LIST"; sleep 2; } \
    | isolate env -i PATH=/usr/bin:/bin HOME="$WORK" timeout 60 "$command" > "$answers" 2> "$WORK/stderr"
  rc=${PIPESTATUS[1]}
  set -e
  if [ "$rc" -ne 0 ]; then
    tail -n 3 "$WORK/stderr" >&2
    die "$command exited with status $rc, not 0 (124 means it did not exit when its input closed; 126 that it cannot run here)"
  fi
}

# 1. The tools, from the program itself, so the manifest cannot drift from it.
echo "==> asking $BINARY for its tools"
ask_for_tools "$BINARY" "$WORK/answers.jsonl"

# 2. The manifest.
STAGE="$WORK/bundle"
mkdir -p "$STAGE/server"
python3 - "$TEMPLATE" "$WORK/answers.jsonl" "$STAGE/manifest.json" "$PROGRAM" "$VERSION" "$PLATFORM" <<'PY'
import json, re, sys
template, answers, out, program, version, platform = sys.argv[1:7]
manifest = json.load(open(template, encoding="utf-8"))
if manifest["name"] != program:
    sys.exit(f"package-mcpb: {template} is named {manifest['name']}, not {program}")
tools = None
for line in open(answers, encoding="utf-8"):
    line = line.strip()
    if not line.startswith("{"):
        continue
    message = json.loads(line)
    if message.get("id") == 2 and "result" in message:
        tools = message["result"].get("tools")
if not tools:
    sys.exit("package-mcpb: the program listed no tools")
def first_sentence(text):
    text = " ".join((text or "").split())
    match = re.match(r"(.+?[.!?])(\s|$)", text)
    sentence = match.group(1) if match else text
    return sentence if len(sentence) <= 200 else sentence[:197].rstrip() + "..."
manifest["version"] = version
manifest["tools"] = [
    {"name": tool["name"], "description": first_sentence(tool.get("description"))}
    for tool in sorted(tools, key=lambda tool: tool["name"])
]
manifest["compatibility"]["platforms"] = [platform]
json.dump(manifest, open(out, "w", encoding="utf-8"), indent=2, ensure_ascii=False)
print(f"    {len(tools)} tools")
PY
cp "$BINARY" "$STAGE/server/$PROGRAM$EXE"
chmod 755 "$STAGE/server/$PROGRAM$EXE"
cp "$ICON" "$STAGE/icon.png"
cp "$ROOT/LICENSE" "$STAGE/LICENSE"
# The notices for the script inside the table preview page (ADR-0014). The file says which
# programs hold that page, so it is true in every bundle.
cp "$ROOT/crates/tn-ckan-server/widget/THIRD-PARTY-NOTICES.txt" "$STAGE/THIRD-PARTY-NOTICES.txt"
# The notices for the data some programs hold. Each entry names its programs.
cp "$ROOT/DATA-NOTICES.txt" "$STAGE/DATA-NOTICES.txt"

# 3. Checked and packed by the official tool.
echo "==> mcpb validate"
"${MCPB[@]}" validate "$STAGE/manifest.json" || die "the manifest was refused"
echo "==> mcpb pack"
rm -f "$BUNDLE"
"${MCPB[@]}" pack "$STAGE" "$BUNDLE" > "$WORK/pack.log" 2>&1 || { tail -n 20 "$WORK/pack.log" >&2; die "mcpb pack failed"; }
[ -s "$BUNDLE" ] || die "no bundle was written"

# 4. The bundle as an assistant gets it: unpacked by the same tool, started from there.
echo "==> starting the program from the unpacked bundle"
"${MCPB[@]}" unpack "$BUNDLE" "$WORK/installed" > "$WORK/unpack.log" 2>&1 || { tail -n 20 "$WORK/unpack.log" >&2; die "mcpb unpack failed"; }
COMMAND="$(python3 - "$WORK/installed" "$PLATFORM" <<'PY'
import json, sys
installed, platform = sys.argv[1:3]
config = json.load(open(f"{installed}/manifest.json", encoding="utf-8"))["server"]["mcp_config"]
command = config.get("platform_overrides", {}).get(platform, {}).get("command", config["command"])
print(command.replace("${__dirname}", installed))
PY
)"
[ -f "$COMMAND" ] || die "the manifest starts $COMMAND, which is not in the bundle"
[ -x "$COMMAND" ] || die "$COMMAND is not executable after unpacking: the bundle lost the program's mode"
ask_for_tools "$COMMAND" "$WORK/installed-answers.jsonl"
python3 - "$WORK/installed/manifest.json" "$WORK/installed-answers.jsonl" <<'PY'
import json, sys
manifest, answers = sys.argv[1:3]
named = sorted(tool["name"] for tool in json.load(open(manifest, encoding="utf-8"))["tools"])
listed = None
for line in open(answers, encoding="utf-8"):
    line = line.strip()
    if line.startswith("{"):
        message = json.loads(line)
        if message.get("id") == 2 and "result" in message:
            listed = sorted(tool["name"] for tool in message["result"]["tools"])
if listed != named:
    sys.exit(f"package-mcpb: the unpacked program lists {listed}, the manifest names {named}")
print(f"    the unpacked program answered and lists the manifest's {len(named)} tools")
PY

(
  cd "$OUT" || exit 1
  name="$(basename "$BUNDLE")"
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$name" > "$name.sha256"; else shasum -a 256 "$name" > "$name.sha256"; fi
)
printf 'package-mcpb: wrote %s (%s bytes, not signed)\n' "$BUNDLE" "$(wc -c < "$BUNDLE" | tr -d ' ')"

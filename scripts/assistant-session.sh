#!/usr/bin/env bash
# Record one run of a real assistant against built servers, with the servers kept off the
# network.
#
# The assistant is the Claude Code command-line client (`claude`). It must be installed and
# signed in, and the run is charged to that account. Each server is started inside
# `unshare -rn`: a server checks its portals when it starts, and this run must not reach them.
#
#   scripts/assistant-session.sh [--out DIR] [--model NAME] PROGRAM [PROGRAM...]
#
# The assistant is asked to call `list_portals` where a server has it, to make one call that
# must fail (a `portal` that does not exist), and to say what it found unclear. Two files are
# written to DIR (default: a new temporary directory):
#
#   session.jsonl  the client's raw stream. Keep it out of the repository: it holds local paths.
#   digest.md      the client, the tools it listed, each call and its answer, the client's own
#                  warnings, and the assistant's remarks. This is what a row of
#                  docs/07-reference/CLIENT-VERIFICATION.md is written from.
set -euo pipefail

out="" model="sonnet" programs=()
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift 2 ;;
    --model) model="$2"; shift 2 ;;
    -h|--help) sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) programs+=("$1"); shift ;;
  esac
done
[ ${#programs[@]} -gt 0 ] || { echo "usage: $0 [--out DIR] [--model NAME] PROGRAM [PROGRAM...]" >&2; exit 2; }
command -v claude >/dev/null 2>&1 || { echo "the Claude Code client (claude) is not installed" >&2; exit 2; }
unshare -rn true 2>/dev/null || { echo "unshare -rn is not available: the servers cannot be kept off the network" >&2; exit 2; }
[ -n "$out" ] || out="$(mktemp -d)"
mkdir -p "$out"

# One MCP server entry per program, named after the program, started with no network.
config="$out/mcp.json" allowed=() names=()
{
  printf '{"mcpServers":{'
  sep=""
  for program in "${programs[@]}"; do
    [ -x "$program" ] || { echo "not an executable: $program" >&2; exit 2; }
    name="$(basename "$program" | sed -e 's/\.exe$//' -e 's/-mcp$//' -e 's/-/_/g')"
    names+=("$name"); allowed+=("mcp__$name")
    printf '%s"%s":{"command":"unshare","args":["-rn","%s"]}' "$sep" "$name" "$(cd "$(dirname "$program")" && pwd)/$(basename "$program")"
    sep=","
  done
  printf '}}\n'
} > "$config"

prompt="You are checking the MCP servers named ${names[*]}. Use only their tools.
1. For each server that has a list_portals tool, call it once.
2. On one server whose search tool takes a portal argument, call that tool once with the query \"eau\" and the portal \"atlantis\", which does not exist. The call is meant to fail.
3. Answer in plain text: (a) for each server, the exact names of the tools it offers you; (b) whether each server's search and fetch reach you as separate tools; (c) what list_portals returned; (d) what the failing call returned, quoting its text exactly; (e) anything in the tool names, descriptions or answers that was unclear or awkward for you as the assistant."

# The client works in an empty directory, so no project file reaches it.
work="$out/work"; mkdir -p "$work"
status=0
( cd "$work" && timeout 420 claude -p "$prompt" --mcp-config "$config" --strict-mcp-config \
    --allowedTools "${allowed[@]}" \
    --disallowedTools Bash Edit Write NotebookEdit WebFetch WebSearch Agent Read Glob Grep \
    --model "$model" --output-format stream-json --verbose < /dev/null \
    > "$out/session.jsonl" 2> "$out/client-stderr.txt" ) || status=$?

python3 -I - "$out" "$status" "$(claude --version 2>/dev/null | head -1)" "${programs[@]}" > "$out/digest.md" <<'PY'
import json, os, platform, re, subprocess, sys, datetime
out, status, client = sys.argv[1], sys.argv[2], sys.argv[3]
programs = sys.argv[4:]
events = []
with open(os.path.join(out, "session.jsonl"), encoding="utf-8", errors="replace") as stream:
    for line in stream:
        try:
            events.append(json.loads(line))
        except ValueError:
            pass
stderr = open(os.path.join(out, "client-stderr.txt"), encoding="utf-8", errors="replace").read().splitlines()
warnings = [l for l in stderr if "ignored in schema" in l or "warn" in l.lower()]
versions = []
for program in programs:
    try:
        text = subprocess.run(["unshare", "-rn", program, "--version"], capture_output=True, text=True, timeout=30).stdout.strip()
    except Exception as error:  # the digest says so rather than guess
        text = f"version not read: {error}"
    versions.append(f"`{os.path.basename(program)}`: {text}")
try:
    pretty = dict(l.rstrip().split("=", 1) for l in open("/etc/os-release") if "=" in l).get("PRETTY_NAME", "").strip('"')
except OSError:
    pretty = ""
print("# Assistant session digest\n")
print(f"- Date (UTC): {datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%d')}")
print(f"- Client: {client}")
print(f"- Operating system: {pretty or platform.system()} ({platform.machine()}, kernel {platform.release()})")
print("- Transport: stdio, each server inside `unshare -rn` (no network)")
print("- Servers: " + "; ".join(versions))
print(f"- Client exit status: {status}\n")
tools, servers = [], []
for event in events:
    if event.get("type") == "system" and event.get("subtype") == "init":
        tools = [t for t in event.get("tools", []) if t.startswith("mcp__")]
        servers = [(s.get("name"), s.get("status")) for s in event.get("mcp_servers", [])]
print("## Servers and tools the client listed\n")
for name, state in servers:
    mine = sorted(t.split("__", 2)[2] for t in tools if t.startswith(f"mcp__{name}__"))
    print(f"- `{name}`: {state}, {len(mine)} tools: " + ", ".join(f"`{t}`" for t in mine))
both = [name for name, _ in servers if f"mcp__{name}__search" in tools and f"mcp__{name}__fetch" in tools]
if len(servers) > 1:
    print(f"\nSeparate `search` and `fetch`: {'yes' if len(both) == len(servers) else 'no'}: "
          f"{len(both)} of {len(servers)} servers reached the assistant with their own `search` and `fetch`, each under its server's name.")
else:
    print("\nSeparate `search` and `fetch`: not tried (one server).")
print("\n## Calls\n")
uses = {}
for event in events:
    content = event.get("message", {}).get("content")
    if not isinstance(content, list):
        continue
    for block in content:
        if block.get("type") == "tool_use" and block.get("name", "").startswith("mcp__"):
            uses[block.get("id")] = block
        elif block.get("type") == "tool_result" and block.get("tool_use_id") in uses:
            use = uses[block["tool_use_id"]]
            body = block.get("content")
            if isinstance(body, list):
                body = "\n".join(part.get("text", "") for part in body if isinstance(part, dict))
            body = str(body)
            cut = body if len(body) <= 3500 else body[:3500] + f"\n[cut here: {len(body)} characters in all]"
            print(f"### `{use['name'].split('__', 2)[2]}` on `{use['name'].split('__', 2)[1]}`\n")
            print(f"Arguments: `{json.dumps(use.get('input'), ensure_ascii=False)}`\n")
            print(f"Error result: {'yes' if block.get('is_error') else 'no'}\n")
            print("```json\n" + cut + "\n```\n")
print("## The client's own warnings\n")
if warnings:
    kinds = {}
    for line in warnings:
        key = re.sub(r' at path .*', '', line.strip())
        kinds[key] = kinds.get(key, 0) + 1
    for key, count in sorted(kinds.items()):
        print(f"- {count} x {key}")
else:
    print("None.")
print("\n## The assistant's answer\n")
for event in events:
    if event.get("type") == "result":
        print(event.get("result") or "(no text)")
PY
echo "$out"
exit "$status"

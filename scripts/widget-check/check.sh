#!/usr/bin/env bash
# Check the MCP Apps table preview page in a real browser engine.
#
#   ./scripts/widget-check/check.sh [screenshot dir]
#   ./scripts/widget-check/check.sh --program <path to a built tn-opendata-mcp> [screenshot dir]
#
# With --program the page is not assembled here: the program is started with no network,
# asked for the page with `resources/read`, and the answer is what the browser loads. That
# is the page an assistant gets.
#
# Builds a small host page around the MCP Apps SDK's own host bridge (AppBridge), loads
# crates/tn-ckan-server/widget/table.html into a sandboxed frame with the SDK file kept
# beside it, and checks the handshake, what is drawn, sorting, the theme, a refused read
# and that portal text which looks like HTML is shown as text.
#
# Needs Node.js with npm, the npm registry on first use, and Playwright with Chromium
# (`npm install -g playwright && npx playwright install chromium` where it is not
# installed). It is not part of ./scripts/ci-local.sh: the gate needs no browser.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
cd "$HERE"
command -v node >/dev/null 2>&1 || { echo "widget-check: node is needed" >&2; exit 2; }
node -e 'require("playwright")' 2>/dev/null || { echo "widget-check: Playwright is needed (see the header of this script)" >&2; exit 2; }
[ -d node_modules/@modelcontextprotocol/ext-apps ] || npm ci --no-audit --no-fund
npx --no-install esbuild host.js --bundle --format=iife --outfile=host.bundle.js --log-level=warning
if [ "${1:-}" = "--program" ]; then
  PROGRAM="${2:?--program needs the path of a built server}"
  shift 2
  [ -x "$PROGRAM" ] || { echo "widget-check: $PROGRAM is not an executable file" >&2; exit 2; }
  # A server's startup checks its portals, and this check must not contact them.
  if unshare -rn true 2>/dev/null; then
    isolate() { unshare -rn "$@"; }
  else
    isolate() {
      HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 ALL_PROXY=http://127.0.0.1:9 \
        http_proxy=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 all_proxy=http://127.0.0.1:9 "$@"
    }
  fi
  WORK="$(mktemp -d)"
  trap 'rm -rf "$WORK"' EXIT
  printf '%s\n' \
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"widget-check","version":"0"}}}' \
    '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
    '{"jsonrpc":"2.0","id":2,"method":"resources/read","params":{"uri":"ui://tn-gov-data/table-preview.html"}}' \
    > "$WORK/requests.jsonl"
  # The program answers each line and exits when its input closes.
  (cat "$WORK/requests.jsonl"; sleep 3) | isolate "$PROGRAM" > "$WORK/answers.jsonl" 2> "$WORK/stderr.log" || true
  node -e '
    const fs = require("node:fs");
    const lines = fs.readFileSync(process.argv[1], "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));
    const answer = lines.find((l) => l.id === 2);
    const page = answer?.result?.contents?.[0];
    if (!page || page.mimeType !== "text/html;profile=mcp-app" || typeof page.text !== "string") {
      console.error("widget-check: the program did not serve the page: " + JSON.stringify(answer).slice(0, 300));
      process.exit(1);
    }
    fs.writeFileSync(process.argv[2], page.text);
    console.log("served by the program: " + Buffer.byteLength(page.text) + " bytes, " + page.mimeType);
  ' "$WORK/answers.jsonl" "$WORK/page.html"
  node check.mjs "$WORK/page.html" --served "${1:-}"
else
  node check.mjs "$ROOT/crates/tn-ckan-server/widget/table.html" \
    "$ROOT/crates/tn-ckan-server/widget/ext-apps-app-with-deps.js" "${1:-}"
fi

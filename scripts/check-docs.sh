#!/usr/bin/env bash
# Validate the documentation tree.
#
# This exists because the first generation of specs drifted from reality in two
# ways CI can actually catch: index files naming documents that do not exist,
# and documents that are empty stubs pretending to be content.
#
# It cannot catch a *wrong* endpoint — only a live probe does that, which is
# what docs/07-reference/RECON-2026-08.md and the smoke-test runbook are for.

set -uo pipefail
cd "$(dirname "$0")/.."

fail=0
err() {
  echo "::error::$*"
  fail=1
}

# --- 1. Every canonical spec named in CLAUDE.md must exist -------------------
echo "==> Canonical spec files"
while IFS= read -r spec; do
  if [ ! -f "docs/02-server-specs/$spec" ]; then
    err "CLAUDE.md names docs/02-server-specs/$spec but it does not exist"
  fi
done < <(grep -oE 'MCP-[0-9]{2}-[a-z0-9-]+\.md' CLAUDE.md | sort -u)

# --- 2. No committed doc may be an empty stub -------------------------------
# A heading and nothing else is worse than no file: the index promises content
# that is not there.
echo "==> Empty stubs"
while IFS= read -r doc; do
  lines=$(grep -cve '^[[:space:]]*$' "$doc" || true)
  if [ "$lines" -lt 3 ]; then
    err "$doc has $lines non-blank lines — write it or remove it from the index"
  fi
done < <(find docs -name '*.md')

# --- 3. The evidence document must exist and stay current -------------------
echo "==> Evidence document"
RECON="docs/07-reference/RECON-2026-08.md"
if [ ! -f "$RECON" ]; then
  err "$RECON is missing — endpoint claims have no evidence base"
else
  for host in catalog.data.gov.tn catalog.agridata.tn catalogue-data.transport.tn \
              www.openculture.gov.tn dataportal.ins.tn; do
    grep -q "$host" "$RECON" || err "$RECON does not mention $host"
  done
fi

# --- 4. Endpoints that live probing proved wrong must not reappear ----------
# Each of these was documented as "Confirmed" or "Verified" and each was false.
#
# Documenting *why* they are wrong is valuable, so a file may reference one if
# it opts in with the marker below. The marker is deliberately explicit: a new
# file cannot reintroduce a dead endpoint by accident, and every legitimate
# mention is greppable.
MARKER='refuted-endpoint-documented'
echo "==> Refuted endpoints"
check_refuted() { # <extended regex> <name shown> <why>
  local hits
  hits=$(grep -rIlE -- "$1" docs/ CLAUDE.md 2>/dev/null || true)
  for f in $hits; do
    grep -q "$MARKER" "$f" && continue
    err "refuted endpoint '$2' ($3) referenced in $f without the '$MARKER' marker"
  done
}
# Each pattern is anchored: dots are literal, and the transport one does not match the real
# host `catalogue-data.transport.tn`, which ends in the same letters.
check_refuted 'www\.agridata\.tn/api'                       'www.agridata.tn/api'          'CMS returning 200 HTML for every path'
check_refuted '(^|[^-.[:alnum:]])data\.transport\.tn/api/3' 'data.transport.tn/api/3'      '404 — API is on catalogue-data.transport.tn'
check_refuted 'openculture\.gov\.tn/apiaction'              'openculture.gov.tn/apiaction' '404 — a typo, and the interface itself is closed by the robots file'
check_refuted 'Contenu/Open-Data'                           'Contenu/Open-Data'            '403 — real path is Contenu/inventaire_donnees'

# --- 5. Index files must not name documents that do not exist ---------------
echo "==> Index integrity"
for index in docs/00-index/DOCS-INDEX.md; do
  [ -f "$index" ] || continue
  while IFS= read -r name; do
    if [ -z "$(find docs -name "$name" -print -quit)" ]; then
      err "$index names '$name' but no such file exists under docs/"
    fi
  done < <(grep -oE '^- [`]?[A-Za-z0-9._/-]+\.md' "$index" | sed 's/^- //; s/`//g; s#.*/##' | sort -u)
done

# --- 5b. …and every document on disk must be named by the index -------------
# The forward check above catches an index entry with no file. It cannot catch
# a file with no index entry, which is the failure that actually happened: the
# 530-line MCP-Server-Engineering-Handbook.md and five reference documents sat
# unreachable from DOCS-INDEX.md for two milestones, and nothing said so.
#
# Matching is by basename, mirroring the forward check. No directory is exempt:
# superseded material is removed, and stays readable in git history.
echo "==> Index completeness"
INDEX="docs/00-index/DOCS-INDEX.md"
if [ -f "$INDEX" ]; then
  indexed=$(grep -oE '[A-Za-z0-9._-]+\.md' "$INDEX" | sort -u)
  while IFS= read -r doc; do
    name=$(basename "$doc")
    if ! grep -qxF "$name" <<<"$indexed"; then
      err "$doc is not named in $INDEX — add it, or remove the file"
    fi
  done < <(find docs -name '*.md')
fi

# --- 6. Relative markdown links must resolve --------------------------------
echo "==> Internal links"
while IFS= read -r file; do
  dir=$(dirname "$file")
  while IFS= read -r target; do
    [ -z "$target" ] && continue
    # Strip any anchor, then resolve relative to the linking file.
    path="${target%%#*}"
    [ -z "$path" ] && continue
    if [ ! -e "$dir/$path" ]; then
      err "$file has a broken link -> $target"
    fi
    # `../../issues` and friends are GitHub repo-relative shortcuts, resolved by
    # GitHub against the repository root rather than the filesystem. Skip them.
  done < <(grep -oE '\]\([^)]+\)' "$file" 2>/dev/null \
             | sed 's/^](//; s/)$//' \
             | grep -vE '^(https?:|mailto:|#|\.\./\.\./)' || true)
done < <(find . -name '*.md' -not -path './target/*' -not -path './.git/*' -not -path '*/node_modules/*')

# --- 7. Derived inventory regions must be current ----------------------------
# `CLAUDE.md` says documents repeating the tree "must be regenerated from the
# tree, never edited by hand". For the whole life of the repository nothing
# regenerated anything, so the rule was intent with no enforcement and the
# documents drifted. This is the enforcement; `regenerate-inventories.sh` is the
# regeneration.
#
# `cargo test -p tn-conformance --test derived_docs` checks the same thing, and
# is the one that actually runs — this step keeps `./scripts/check-docs.sh` the
# single human-facing doc command it is documented as being.
echo "==> Derived inventories"
./scripts/regenerate-inventories.sh --check ||
  err "a derived inventory is stale — run ./scripts/regenerate-inventories.sh and commit"

# --- 8. No runbook fetches a certificate over plain HTTP ---------------------
#
# A runbook downloaded an intermediate certificate over HTTP and added it to a
# CA bundle at a fixed path under /tmp (#254). The check is its own script so a
# test can run it on a fixture.
echo "==> Runbook trust anchors"
./scripts/check-runbook-trust-anchors.sh ||
  err "a runbook fetches a certificate over plain HTTP or keeps a CA bundle at a fixed /tmp path"

# --- 9. Every decision record states its status, date and owner ------------
#
# A record without them reads like a proposal (#315). The check is its own
# script so a test can run it on a fixture.
echo "==> Decision records"
./scripts/check-decision-records.sh ||
  err "a decision record lacks its status, date or owner"

# --- 10. Every diagram image was rendered from its source as it is now --------
#
# The images under docs/assets/diagrams are committed beside their sources. An
# image records the hash of the source and style it was rendered from, so this
# needs no Graphviz (#454).
echo "==> Diagrams"
./scripts/render-diagrams.sh --check ||
  err "a diagram image is stale or has no source — run ./scripts/render-diagrams.sh and commit"

if [ "$fail" -eq 0 ]; then
  echo "Doc tree OK."
else
  echo "Doc tree check FAILED."
fi
exit "$fail"

#!/usr/bin/env bash
#
# Rewrite the derived inventory regions of the architecture docs from the tree.
#
#   ./scripts/regenerate-inventories.sh                 # rewrite every target in place
#   ./scripts/regenerate-inventories.sh --check         # exit 1 if a target is stale
#   ./scripts/regenerate-inventories.sh --stdout <doc>  # render one target, write nothing
#
# # Why this exists
#
# `Claude.md` has always said it:
#
#   "The authoritative lists are the tree itself — crates/*/Cargo.toml,
#    servers/*/Cargo.toml, and tests/conformance/golden/tool-surface.txt for the
#    tool surface. Any document repeating them is derived and must be
#    regenerated from the tree, never edited by hand."
#
# Nothing regenerated anything. `check-docs.sh` validates the *structure* of the
# doc tree — index integrity both ways, empty stubs, refuted endpoints, link
# resolution — and never its content. So every derived document was maintained by
# hand, the rule was intent with no enforcement, and the documents drifted:
#
#   - `scripts/package-release.sh` and the `Dockerfile` each named seven server
#     binaries while `servers/` held eight, so every archive and every container
#     image would have shipped one server short with nothing failing.
#   - Ten documents said "seven programs", one of them directly above a table
#     with eight rows.
#   - `repo-architecture.md` — the file `Claude.md` designates as the inventory —
#     said "No binary exists for MCP-06" under a heading reading "The eight
#     binaries".
#
# Each was repaired by hand, which is the practice the rule forbids, so the
# repair reproduced the cause. This is the missing half.
#
# # Shape
#
# Generated content lives in marked regions *inside* documents that already
# exist, because `Claude.md` also says "Nothing is generated into the doc tree" —
# no new files, no `docs/08-generated/`. The marker pattern is
# `readme-for-archive.sh`'s, and so is the rule that matters most: a document
# missing its markers is **refused**, never passed through unchanged. A
# substitution that quietly stops matching restores the original defect with
# nothing to notice it.
#
# `tests/conformance/tests/derived_docs.rs` drives this file and fails when a
# committed document differs from what this would render.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

die() {
  echo "regenerate-inventories: $*" >&2
  exit 1
}

# Documents carrying generated regions. One for now; the list is the only place
# a second target needs adding.
TARGETS="docs/05-architecture/repo-architecture.md"

# The regions a given document is expected to declare.
#
# Checked in both directions: a region named here and absent from the document
# is an error, and so is a `derived-*` marker in the document that this script
# does not know — the latter would otherwise sit there generating nothing, which
# is exactly the silent failure this whole mechanism exists to prevent.
regions_for() {
  case "$1" in
    docs/05-architecture/repo-architecture.md) echo "stamp fixtures tests scripts workflows" ;;
    *) die "no regions declared for '$1'" ;;
  esac
}

# --------------------------------------------------------------- renderers

# § 8. Every file under `tests/`, one per line, so a diff points at the file
# that changed rather than at a count.
render_tests() {
  local files file last
  files=""
  while IFS= read -r file; do
    files="${files}${file}"$'\n'
  done < <(find tests/conformance/tests -maxdepth 1 -name '*.rs' -exec basename {} \; | LC_ALL=C sort)

  [ -n "$files" ] || die "no test files found under tests/conformance/tests — refusing to \
write an inventory claiming none"

  last="$(printf '%s' "$files" | tail -1)"

  echo '```text'
  echo 'tests/'
  echo '└── conformance/          the only top-level suite'
  echo '    ├── golden/tool-surface.txt'
  echo '    └── tests/'
  printf '%s' "$files" | while IFS= read -r file; do
    if [ "$file" = "$last" ]; then
      echo "        └── ${file}"
    else
      echo "        ├── ${file}"
    fi
  done
  echo '```'
}

# § 10. A table rather than a tree: the purpose lines carry markdown emphasis
# that a code fence would show as literal asterisks.
#
# The purpose column is the first `# ` comment after the shebang. Every script
# already had one, so this enforces a convention rather than inventing it — and
# a script without one is refused, because a blank cell is how a list starts
# lying quietly.
render_scripts() {
  local file name purpose found
  found=0
  echo '| Script | Does |'
  echo '|---|---|'
  while IFS= read -r file; do
    name="$(basename "$file")"
    purpose="$(sed -n '2,12{/^# ./{s/^# //;p;q;}}' "$file")"
    [ -n "$purpose" ] || die "scripts/${name} has no purpose line — the first '# ' comment \
after the shebang is what § 10 prints, and an empty cell is a list that has started lying"
    echo "| \`${name}\` | ${purpose} |"
    found=$((found + 1))
  done < <(find scripts -maxdepth 1 -name '*.sh' | LC_ALL=C sort)
  [ "$found" -gt 0 ] || die "no scripts found under scripts/"
}

# § 12. Name and triggers, both read from the file.
#
# The triggers column is the part that pays. § 12 did not merely miscount: it
# asserted that live portal checks run "rather than on a schedule" while
# `portal-drift.yml` carried a weekly cron. No count guard could ever have
# caught that; reading `on:` can.
render_workflows() {
  local file name triggers block found
  found=0
  echo '| Workflow | Name | Runs on |'
  echo '|---|---|---|'
  while IFS= read -r file; do
    name="$(sed -n 's/^name:[[:space:]]*//p' "$file" | head -1)"
    [ -n "$name" ] || die "$(basename "$file") has no 'name:' — § 12 prints it"
    block="$(awk '/^on:/{p=1;next} p&&/^[a-z]/{p=0} p{print}' "$file")"
    triggers=""
    printf '%s' "$block" | grep -qE '^  push:' && {
      if printf '%s' "$block" | grep -qE '^    tags:'; then
        triggers="tag \`v*\`"
      else
        triggers="push to \`main\`"
      fi
    }
    printf '%s' "$block" | grep -qE '^  pull_request:' &&
      triggers="${triggers:+${triggers}, }pull request"
    if printf '%s' "$block" | grep -qE '^  schedule:'; then
      local cron
      cron="$(printf '%s' "$block" | sed -n 's/^.*cron:[[:space:]]*"\(.*\)".*$/\1/p' | head -1)"
      triggers="${triggers:+${triggers}, }schedule \`${cron}\`"
    fi
    printf '%s' "$block" | grep -qE '^  workflow_dispatch:' &&
      triggers="${triggers:+${triggers}, }manual"
    [ -n "$triggers" ] || die "$(basename "$file") declares no recognised trigger"
    echo "| \`$(basename "$file")\` | ${name} | ${triggers} |"
    found=$((found + 1))
  done < <(find .github/workflows -maxdepth 1 -name '*.yml' | LC_ALL=C sort)
  [ "$found" -gt 0 ] || die "no workflows found under .github/workflows/"
}

# The header counts. No date: a generator that stamps today can never satisfy
# "regeneration is a no-op", and a freshness date is worthless once a test
# proves freshness. `Last regenerated: 2026-08-16` is gone for that reason.
render_stamp() {
  local crates servers tools scripts workflows suites
  crates=$(find crates -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ')
  servers=$(find servers -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ')
  tools=$(grep -cvE '^[[:space:]]*(#|$)' tests/conformance/golden/tool-surface.txt)
  scripts=$(find scripts -maxdepth 1 -name '*.sh' | wc -l | tr -d ' ')
  workflows=$(find .github/workflows -maxdepth 1 -name '*.yml' | wc -l | tr -d ' ')
  suites=$(find tests/conformance/tests -maxdepth 1 -name '*.rs' | wc -l | tr -d ' ')
  echo "Derived from the tree: ${crates} crates, ${servers} binaries, ${tools} tools,"
  echo "${scripts} scripts, ${workflows} workflows, ${suites} conformance suites."
  echo
  echo 'Regenerate with `./scripts/regenerate-inventories.sh`.'
  echo '`cargo test -p tn-conformance --test derived_docs` fails when this file is stale.'
}

# § 9. Directory names and file counts.
#
# The per-directory prose that used to live inside this fence moved below it:
# "recorded Action API and DataStore responses" is judgement about what a
# fixture is *for*, and nothing in the tree states it. The names and the counts
# are what drifted — this listed seven directories while `fixtures/` held nine.
render_fixtures() {
  local dirs dir name count last noun
  dirs=""
  while IFS= read -r dir; do
    dirs="${dirs}${dir}"$'\n'
  done < <(find fixtures -mindepth 1 -maxdepth 1 -type d | LC_ALL=C sort)
  [ -n "$dirs" ] || die "no fixture directories found under fixtures/"
  last="$(printf '%s' "$dirs" | tail -1)"

  echo '```text'
  echo 'fixtures/'
  printf '%s' "$dirs" | while IFS= read -r dir; do
    name="$(basename "$dir")"
    count=$(find "$dir" -type f | wc -l | tr -d ' ')
    if [ "$count" -eq 1 ]; then noun="file"; else noun="files"; fi
    if [ "$dir" = "$last" ]; then
      printf '└── %-9s %s %s\n' "${name}/" "$count" "$noun"
    else
      printf '├── %-9s %s %s\n' "${name}/" "$count" "$noun"
    fi
  done
  echo '```'
}

render_region() {
  case "$1" in
    stamp) render_stamp ;;
    fixtures) render_fixtures ;;
    tests) render_tests ;;
    scripts) render_scripts ;;
    workflows) render_workflows ;;
    *) die "no renderer for region '$1'" ;;
  esac
}

# --------------------------------------------------------------- machinery

# Every `derived-*` region the document declares, in order of appearance.
declared_regions() {
  sed -n 's/^<!-- derived-\([a-z-]*\):start -->$/\1/p' "$1"
}

# Fail unless the document's markers are well formed and match `regions_for`.
validate_markers() {
  local doc="$1" region starts ends declared expected
  expected="$(regions_for "$doc" | tr ' ' '\n' | sed '/^$/d' | LC_ALL=C sort)"
  declared="$(declared_regions "$doc" | LC_ALL=C sort)"

  [ -n "$declared" ] || die "$doc has no '<!-- derived-*:start -->' markers — the \
substitution would silently do nothing and leave the file stale"

  for region in $expected; do
    starts="$(grep -c "^<!-- derived-${region}:start -->$" "$doc" || true)"
    ends="$(grep -c "^<!-- derived-${region}:end -->$" "$doc" || true)"
    [ "$starts" -eq 1 ] || die "$doc has ${starts} '<!-- derived-${region}:start -->' \
markers; expected exactly 1"
    [ "$ends" -eq 1 ] || die "$doc has ${ends} '<!-- derived-${region}:end -->' markers; \
expected exactly 1 — a region with a start and no end cannot be replaced"
    # Order, so a hand edit that swaps them does not silently swallow the file.
    local start_line end_line
    start_line="$(grep -n "^<!-- derived-${region}:start -->$" "$doc" | cut -d: -f1)"
    end_line="$(grep -n "^<!-- derived-${region}:end -->$" "$doc" | cut -d: -f1)"
    [ "$start_line" -lt "$end_line" ] || die "$doc has derived-${region}:end before :start"
  done

  if [ "$declared" != "$expected" ]; then
    die "$doc declares regions [$(echo "$declared" | tr '\n' ' ')] but this script knows \
[$(echo "$expected" | tr '\n' ' ')]. A marker nobody renders generates nothing, silently."
  fi
}

# Render one document to stdout, markers re-emitted verbatim.
render_doc() {
  local doc="$1" region content tmp
  validate_markers "$doc"

  cp "$doc" "$doc.rendering.$$"
  for region in $(regions_for "$doc"); do
    content="$(render_region "$region")"
    tmp="$doc.region.$$"
    awk -v region="$region" -v content="$content" '
      $0 == "<!-- derived-" region ":start -->" {
        print
        print content
        skipping = 1
        next
      }
      $0 == "<!-- derived-" region ":end -->" { skipping = 0 }
      !skipping { print }
    ' "$doc.rendering.$$" > "$tmp"
    mv "$tmp" "$doc.rendering.$$"
  done
  cat "$doc.rendering.$$"
  rm -f "$doc.rendering.$$"
}

# --------------------------------------------------------------- entry points

MODE="${1:-render}"

case "$MODE" in
  --stdout)
    doc="${2:?usage: regenerate-inventories.sh --stdout <doc>}"
    render_doc "$doc"
    ;;
  --check)
    stale=""
    for doc in $TARGETS; do
      if ! render_doc "$doc" | diff -q - "$doc" >/dev/null 2>&1; then
        stale="${stale} ${doc}"
      fi
    done
    if [ -n "$stale" ]; then
      echo "regenerate-inventories: stale:${stale}" >&2
      echo "regenerate-inventories: run ./scripts/regenerate-inventories.sh and commit" >&2
      exit 1
    fi
    echo "Derived inventories are current."
    ;;
  render)
    for doc in $TARGETS; do
      # Rendered to a sibling and moved, never truncating the input before it
      # has been read.
      render_doc "$doc" > "$doc.regen.$$"
      mv "$doc.regen.$$" "$doc"
      echo "==> $doc"
    done
    ;;
  *)
    die "unknown option '$MODE' — expected --check, --stdout <doc>, or no argument"
    ;;
esac

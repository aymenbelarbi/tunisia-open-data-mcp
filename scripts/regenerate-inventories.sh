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

# Refusing has to reach the exit code, not just the terminal.
#
# Most of this script renders through command and process substitution —
# `$(tools_for_binary …)`, `< <(crate_order)` — and a plain `exit 1` inside one
# of those kills the subshell and nothing else. The parent carries on, prints
# the rest of the document and exits 0. Measured, not theorised: the tool-count
# and dependency-cycle refusals each printed their message and then reported
# success, so `--check` would have said "Derived inventories are current" about
# a render that had already failed.
#
# That is the precise failure this whole mechanism exists to prevent — a
# substitution that quietly stops working while the check goes green — so it
# would have been a fitting way to ship it. `$$` stays the top-level shell's PID
# inside every subshell bash creates here, so signalling it and trapping the
# signal turns any `die`, at any depth, into a non-zero exit from the script.
TOP_PID="$$"

# Scratch space, removed however this script ends.
#
# The first version rendered into `<doc>.rendering.$$` beside the document and
# removed it on the last line, which every `die` skipped. Thirteen of them
# accumulated in `docs/05-architecture/` during one afternoon of testing
# refusals, and two were committed — near-identical copies of the architecture
# map, tracked, sitting next to it. Bash resets caught traps inside the
# subshells this script renders in, so a directory removed by the top-level
# shell is the thing that survives a refusal at any depth.
WORKDIR="$(mktemp -d "${TMPDIR:-/tmp}/regenerate-inventories.XXXXXX")"
trap 'rm -rf "$WORKDIR"' EXIT
trap 'rm -rf "$WORKDIR"; exit 1' TERM

die() {
  echo "regenerate-inventories: $*" >&2
  kill -s TERM "$TOP_PID" 2>/dev/null || true
  exit 1
}

# Documents carrying generated regions.
TARGETS="docs/05-architecture/repo-architecture.md
docs/03-build-playbook/RUST-SHARED-CRATES.md"

# The regions a given document is expected to declare.
#
# Checked in both directions: a region named here and absent from the document
# is an error, and so is a `derived-*` marker in the document that this script
# does not know — the latter would otherwise sit there generating nothing, which
# is exactly the silent failure this whole mechanism exists to prevent.
regions_for() {
  case "$1" in
    docs/05-architecture/repo-architecture.md)
      echo "stamp crates binaries tools fixtures tests scripts workflows" ;;
    docs/03-build-playbook/RUST-SHARED-CRATES.md) echo "crates-brief" ;;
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
    # awk, not `sed -n '2,12{/^# ./{…;p;q;}}'`: BSD sed, which macOS ships, wants a
    # `;` between the two closing braces and refused the GNU spelling, so § 10 did
    # not render on macOS (CI run 47819726393).
    purpose="$(awk 'NR >= 2 && NR <= 12 && /^# ./ { sub(/^# /, ""); print; exit }' "$file")"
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

# The `name` of a manifest. A manifest without one is refused, not skipped.
#
# Found by accident, which is the only way this kind of thing is found: a probe
# truncated `crates/tn-observability/Cargo.toml` to nothing, and instead of
# failing, the crate simply left § 4.1 — one row shorter, no message, exit 0.
# A missing row is precisely the defect that shipped seven of eight binaries.
manifest_name() {
  local name
  name="$(sed -n 's/^name[[:space:]]*=[[:space:]]*"\(.*\)"$/\1/p' "$1" | head -1)"
  [ -n "$name" ] || die "$1 has no 'name' — a manifest this script cannot name is a row \
that would silently vanish from the document"
  echo "$name"
}

# One row per directory, no more and no fewer.
#
# `package-release.sh:43` already carries this shape for `servers/`, and it is
# there because the list it replaced was one short. A directory holding no
# `Cargo.toml` is otherwise invisible to a `crates/*/Cargo.toml` glob: the
# document renders cleanly, one row lighter, and reads as complete.
rows_match_directories() {
  local rendered="$1" dir="$2" directories
  directories=$(find "$dir" -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ')
  [ "$rendered" -gt 0 ] || die "no manifests found under ${dir}/ — refusing to write an \
inventory claiming none exist"
  [ "$rendered" -eq "$directories" ] || die "rendered ${rendered} rows for ${dir}/ but it \
holds ${directories} directories. One of them has no readable Cargo.toml, and a row that \
never renders is a row nobody misses."
}

# The `description` of a manifest, or empty.
manifest_description() {
  sed -n 's/^description[[:space:]]*=[[:space:]]*"\(.*\)"$/\1/p' "$1" | head -1
}

# The internal (`tn-*`) entries of a manifest's `[dependencies]`, sorted, space
# separated. Stops at the next section header, so `[dev-dependencies]` — which
# is test wiring, not architecture — is deliberately excluded.
internal_deps() {
  awk '/^\[dependencies\]/{p=1;next} /^\[/{p=0} p' "$1" |
    sed -n 's/^\(tn-[a-z0-9-]*\).*/\1/p' | LC_ALL=C sort -u | tr '\n' ' '
}

# § 4.1. The `Owns` column is each crate's manifest `description`.
#
# That is a deliberate substitution and the one thing to judge here. The
# hand-written column was in places better — it named `ResultEnvelope` and
# `CallId` — and in places wrong, because nothing checked it: it credited
# `tn-mcp-security` with the host allowlist that lives in `tn-http`, and it
# listed one internal dependency for `tn-mcp-common` where the manifest declares
# two. The descriptions were rewritten to carry the specifics the column had, so
# the fact now lives once, in the more public of the two places — these crates
# are published, and a wrong `description` is wrong on crates.io.
#
# One thing did not survive: the tool counts ("**Seventeen of the twenty-five
# tools.**"). They restate § 4.2 and § 6, which are generated, and a count is
# the part of a sentence most likely to go stale.
#
# Rows are in dependency order: a crate appears only after everything it
# depends on, and crates that become eligible together are sorted by name. Both
# halves are derived, so the ordering cannot drift, and it carries the same
# information the hand-ordering was reaching for — leaves first,
# `tn-ckan-server` last because it sits on eight of the other ten.
#
# Sorting by dependency *count* instead was the first attempt and was subtly
# wrong: `tn-ckan-client` and `tn-mcp-common` both declare two, so the table put
# a crate directly above its own dependency.
#
# A cycle makes this terminate with crates left over, and that is a `die`.
# `tn-mcp-common`'s manifest comment asserts the graph "stays acyclic"; nothing
# checked it until now.
crate_order() {
  local remaining name deps dep manifest ready emitted progress
  emitted=" "
  remaining=""
  for manifest in crates/*/Cargo.toml; do
    remaining="${remaining}$(manifest_name "$manifest") "
  done

  while [ -n "${remaining// /}" ]; do
    ready=""
    for name in $remaining; do
      deps="$(internal_deps "crates/${name}/Cargo.toml")"
      progress=1
      for dep in $deps; do
        case "$emitted" in *" ${dep} "*) ;; *) progress=0 ;; esac
      done
      [ "$progress" -eq 1 ] && ready="${ready}${name} "
    done
    [ -n "$ready" ] || die "crates/ has a dependency cycle: [${remaining% }] can never \
be ordered, because every one of them depends on another still in that set"
    for name in $(printf '%s\n' $ready | LC_ALL=C sort); do
      echo "$name"
      emitted="${emitted}${name} "
      remaining="${remaining/ $name / }"
      remaining="${remaining#$name }"
    done
  done
}

render_crates() {
  local name description deps found
  found=0
  echo '| Crate | Owns | Depends on (internal) |'
  echo '|---|---|---|'
  while IFS= read -r name; do
    description="$(manifest_description "crates/${name}/Cargo.toml")"
    [ -n "$description" ] || die "crates/${name} has no description — § 4.1's 'Owns' \
column has no other source, and an empty cell is a list that has started lying"
    deps="$(internal_deps "crates/${name}/Cargo.toml")"
    if [ -z "$deps" ]; then
      echo "| \`${name}\` | ${description} | — |"
    else
      echo "| \`${name}\` | ${description} | $(printf '`%s`, ' $deps | sed 's/, $//') |"
    fi
    found=$((found + 1))
  done < <(crate_order)
  rows_match_directories "$found" crates
}

# How many tools a binary advertises.
#
# Column 1 of the golden surfaces is the server name, so every binary resolves
# directly: the four recommended servers from tool-surface.txt, and the four
# single-portal CKAN binaries from single-portal-surface.txt, since each lists
# only the tools its portal serves (TOOL-06). A binary in neither resolves
# through its internal dependency set: one with a byte-identical set to a
# binary that *is* pinned serves the same tools.
#
# Zero or several matches is a `die`, never a guess. A tool count invented by a
# generator is worse than the hand-written one it replaced, because it wears the
# authority of having been derived.
tools_for_binary() {
  local binary="$1" manifest="$2" direct deps candidates other other_name count
  # Counted in awk, not with `wc -l`: BSD wc, which macOS ships, pads the number
  # with spaces, and a padded count split `name:count` into two words below, so a
  # single candidate read as two and the table refused to render on macOS.
  direct="$(awk -v b="$binary" '$1 == b { n++ } END { print n + 0 }' \
    tests/conformance/golden/tool-surface.txt tests/conformance/golden/single-portal-surface.txt)"
  if [ "$direct" -gt 0 ]; then
    echo "$direct"
    return
  fi

  deps="$(internal_deps "$manifest")"
  candidates=""
  for other in servers/*/Cargo.toml; do
    other_name="$(manifest_name "$other")"
    [ "$other_name" != "$binary" ] || continue
    count="$(awk -v b="$other_name" '$1 == b { n++ } END { print n + 0 }' tests/conformance/golden/tool-surface.txt)"
    [ "$count" -gt 0 ] || continue
    [ "$(internal_deps "$other")" = "$deps" ] || continue
    candidates="${candidates}${other_name}:${count} "
  done

  # Word count by the shell, not `wc -w`, for the same padding reason.
  # shellcheck disable=SC2086 # splitting on spaces is the point
  set -- $candidates
  case "$#" in
    1) echo "${candidates%% *}" | cut -d: -f2 ;;
    0) die "${binary} is absent from the golden tool surface and no binary in it has \
its internal dependency set [${deps% }]. Its tool count has no source — add it to \
tests/conformance/golden/tool-surface.txt rather than letting § 4.2 guess." ;;
    *) die "${binary} is absent from the golden tool surface and ${candidates% } all \
share its internal dependency set [${deps% }], so the count is ambiguous. Add \
${binary} to the golden surface." ;;
  esac
}

# § 4.2. The portal each binary serves is *not* here.
#
# It was a column, and it is the one fact in the table with no source in the
# tree: the three non-CKAN binaries name no host anywhere, and the five CKAN
# ones name a `PortalId` variant whose host mapping lives in another crate.
# Deriving it would mean a hand-written binary→host table inside the generator —
# the exact thing this script exists to abolish, moved somewhere less visible.
#
# So it moved to § 5, which already carried the same mapping in prose with the
# reasoning attached, and `the_binary_strategy_names_every_binary` holds § 5 to
# naming all of them. That deletes a duplication rather than creating one.
render_binaries() {
  local manifest name deps found
  found=0
  echo '| Binary | Tools | Depends on |'
  echo '|---|---|---|'
  while IFS= read -r manifest; do
    name="$(manifest_name "$manifest")"
    [ -n "$name" ] || die "$manifest has no name"
    deps="$(internal_deps "$manifest")"
    [ -n "$deps" ] || die "${name} declares no internal dependencies, which cannot be \
right for a binary in this workspace — all substance lives in the library crates"
    echo "| \`${name}\` | $(tools_for_binary "$name" "$manifest") | \
$(printf '`%s`, ' $deps | sed 's/, $//') |"
    found=$((found + 1))
  done < <(
    for manifest in servers/*/Cargo.toml; do
      echo "$(manifest_name "$manifest") ${manifest}"
    done | LC_ALL=C sort | awk '{print $2}'
  )
  rows_match_directories "$found" servers
}

# § 6. Straight out of the golden surface, which is the contract with clients.
#
# No count sentence above it: the golden file is the count, the stamp states it,
# and `every_document_that_states_a_tool_count_states_a_real_one` checks it.
render_tools() {
  local golden servers server tools
  golden="tests/conformance/golden/tool-surface.txt"
  servers="$(grep -vE '^[[:space:]]*(#|$)' "$golden" | awk '{print $1}' | LC_ALL=C sort -u)"
  [ -n "$servers" ] || die "no servers found in ${golden}"

  echo '| Server | Tools |'
  echo '|---|---|'
  for server in $servers; do
    tools="$(awk -v s="$server" '$1 == s {print $2}' "$golden" | LC_ALL=C sort |
      sed 's/^/`/; s/$/`/' | tr '\n' ' ')"
    [ -n "$tools" ] || die "${server} appears in ${golden} with no tools"
    echo "| \`${server}\` | $(echo "$tools" | sed 's/ $//; s/` `/`, `/g') |"
  done
}

# `RUST-SHARED-CRATES.md`'s shorter table: responsibility, no dependency edges.
#
# The same source and the same order as § 4.1, two columns instead of three,
# because that document says in its own header that the inventory *with*
# dependency edges lives in `repo-architecture.md`. Rendering the wide table in
# both places would make that sentence false and give a reader two tables to
# reconcile; rendering neither would leave the build playbook pointing at
# another document for the list it is about.
#
# What this replaces was wrong in the way an unchecked list always eventually
# is: `tn-html-crawl` was described as "HTML discovery for the TYPO3 portal —
# and the **two** environment tools", written before the interior server existed
# and never revisited. It crawls two portals and holds four tools.
render_crates_brief() {
  local name description found
  found=0
  echo '| Crate | Responsibility |'
  echo '|---|---|'
  while IFS= read -r name; do
    description="$(manifest_description "crates/${name}/Cargo.toml")"
    [ -n "$description" ] || die "crates/${name} has no description"
    echo "| \`${name}\` | ${description} |"
    found=$((found + 1))
  done < <(crate_order)
  rows_match_directories "$found" crates
}

render_region() {
  case "$1" in
    stamp) render_stamp ;;
    crates) render_crates ;;
    crates-brief) render_crates_brief ;;
    binaries) render_binaries ;;
    tools) render_tools ;;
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
#
# Everything intermediate lives in `$WORKDIR`, so a refusal partway through
# leaves nothing beside the document. Nothing is written next to the document
# at all — the caller decides what to do with stdout.
render_doc() {
  local doc="$1" region content working staged
  validate_markers "$doc"

  working="${WORKDIR}/rendering.$$"
  staged="${WORKDIR}/region.$$"
  cp "$doc" "$working"
  for region in $(regions_for "$doc"); do
    content="$(render_region "$region")"
    # The region text goes through the environment, not `-v`. A `-v` value is
    # escape-processed, so a backslash in it is altered, and the BWK awk macOS
    # ships refuses one containing a newline outright ("newline in string") --
    # which failed every macOS CI run of the derived-docs tests (AUD-02).
    # ENVIRON is POSIX, takes any bytes, and is read verbatim.
    TN_REGION_CONTENT="$content" awk -v region="$region" '
      $0 == "<!-- derived-" region ":start -->" {
        print
        print ENVIRON["TN_REGION_CONTENT"]
        skipping = 1
        next
      }
      $0 == "<!-- derived-" region ":end -->" { skipping = 0 }
      !skipping { print }
    ' "$working" > "$staged"
    mv "$staged" "$working"
  done
  cat "$working"
  rm -f "$working"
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
      # Rendered fully into scratch space first, so the input is never
      # truncated before it has been read and a refusal cannot leave a
      # half-written document. The sibling exists only once the render has
      # already succeeded, and only long enough to be renamed onto the target.
      render_doc "$doc" > "${WORKDIR}/rendered.$$"
      cp "${WORKDIR}/rendered.$$" "$doc.regen.$$"
      mv "$doc.regen.$$" "$doc"
      echo "==> $doc"
    done
    ;;
  *)
    die "unknown option '$MODE' — expected --check, --stdout <doc>, or no argument"
    ;;
esac

#!/usr/bin/env bash
# Render the documentation's diagrams: every docs/assets/diagrams/<name>.dot becomes <name>.svg.
#
#   ./scripts/render-diagrams.sh            # render all
#   ./scripts/render-diagrams.sh --check    # fail if an image was not rendered from its source as it is now
#   ./scripts/render-diagrams.sh <name>...  # render the named diagrams only
#
# One style for every diagram lives here, not in the sources. A source says what a thing
# is and this script turns that into colours, shapes and fonts, so one diagram cannot drift
# from the others:
#
#   nodes   kind=actor (a person or their assistant)   kind=program (one of the servers)
#           kind=portal (a government portal)          kind=step (something that happens)
#           kind=decision (a question, drawn as a diamond)
#           kind=ok (a good end)   kind=stop (a refusal or a failure)
#           kind=doc (a document or a file)   kind=store (a cache or a disk)
#           kind=plain (a caption with no box)
#   edges   kind=no (the path taken when a check fails)   kind=back (what comes back)
#   groups  kind=group inside `subgraph cluster_x { ... }`
#   labels  <B>name</B>, <small>second line</small>, <code>tool_or_file_name</code>
#
# A source starts with two comment lines, which the image carries for screen readers and
# which the page embedding it repeats as its alt text, and has one `// @style` line where
# the shared settings go:
#
#   // title: How a question becomes an answer
#   // alt: You ask the assistant, which calls a server on your computer, which reads a portal.
#   digraph question_to_answer {
#     // @style
#     rankdir=LR;
#     you [kind=actor label=<<B>You</B>>];
#   }
#
# A diagram shows structure. A figure that changes (a tool count, a dataset count, a date)
# stays in the text beside it, where the guards check it.
#
# Rendering needs Graphviz (`dot`). The images are committed, so reading the documentation
# never needs it, and neither does `--check`: an image records the hash of the source and
# style it was rendered from, and `--check` compares that record with the source as it is
# now. It therefore catches a source or a style edited without a fresh render. It does not
# catch an image edited by hand.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$ROOT/docs/assets/diagrams"
die() { printf 'render-diagrams: %s\n' "$*" >&2; exit 2; }

CHECK=0
NAMES=()
for arg in "$@"; do
  case "$arg" in
    --check) CHECK=1 ;;
    -h|--help) sed -n '2,39p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) die "unknown option $arg" ;;
    *) NAMES+=("$arg") ;;
  esac
done

# The one style. Colours are a light, flat palette on a white card, so an image reads the
# same on a light page and a dark one. Meaning never rests on colour alone: each kind also
# has its own shape or border.
FONT='Helvetica,Arial,sans-serif'
PREAMBLE="  graph [bgcolor=\"#FFFFFF\" pad=\"0.25\" nodesep=\"0.35\" ranksep=\"0.55\" fontname=\"$FONT\" fontsize=\"10\" fontcolor=\"#334155\" labeljust=\"l\" splines=\"spline\"];
  node  [shape=\"box\" style=\"rounded,filled\" fillcolor=\"#F8FAFC\" color=\"#94A3B8\" penwidth=\"1.2\" fontname=\"$FONT\" fontsize=\"11\" fontcolor=\"#0F172A\" margin=\"0.16,0.09\"];
  edge  [color=\"#64748B\" penwidth=\"1.1\" arrowsize=\"0.7\" fontname=\"$FONT\" fontsize=\"9\" fontcolor=\"#334155\"];"

expand() { # stdin: a .dot source; stdout: the same with the style applied
  sed -e "s|^\([[:space:]]*\)// @style[[:space:]]*\$|$(printf '%s' "$PREAMBLE" | sed -e 's/[&|\\]/\\&/g' | awk 'BEGIN{ORS="\\n"} {print}')|" \
      -e 's|<small>|<FONT POINT-SIZE="9" COLOR="#475569">|g' -e 's|</small>|</FONT>|g' \
      -e 's|<code>|<FONT FACE="Menlo,Consolas,Liberation Mono,monospace" POINT-SIZE="10">|g' -e 's|</code>|</FONT>|g' \
      -e 's|kind=actor|fillcolor="#EEF2FF" color="#6366F1"|g' \
      -e 's|kind=program|fillcolor="#ECFDF5" color="#059669"|g' \
      -e 's|kind=portal|fillcolor="#FFF7ED" color="#D97706"|g' \
      -e 's|kind=doc|shape="note" style="filled" fillcolor="#FFFFFF" color="#64748B"|g' \
      -e 's|kind=store|shape="cylinder" style="filled" fillcolor="#F8FAFC" color="#64748B"|g' \
      -e 's|kind=decision|shape="diamond" style="filled" fillcolor="#FEFCE8" color="#CA8A04" margin="0.04,0.02"|g' \
      -e 's|kind=ok|fillcolor="#F0FDF4" color="#16A34A" penwidth="1.6"|g' \
      -e 's|kind=stop|fillcolor="#FEF2F2" color="#DC2626" style="rounded,filled,dashed"|g' \
      -e 's|kind=step|fillcolor="#F8FAFC" color="#94A3B8"|g' \
      -e 's|kind=group|style="rounded,filled" fillcolor="#F8FAFC" color="#CBD5E1" penwidth="1" fontsize="10" fontcolor="#475569"|g' \
      -e 's|kind=plain|shape="plain" style="" fontcolor="#475569" fontsize="10"|g' \
      -e 's|kind=no|color="#DC2626" fontcolor="#B91C1C" style="dashed"|g' \
      -e 's|kind=back|color="#94A3B8" style="dashed"|g' \
      -e 's|kind=hidden|style="invis"|g'
}

source_hash() { # <name>: the hash of the source with the style applied, which an image records
  expand < "$DIR/$1.dot" | sha256sum | cut -d' ' -f1
}

render() { # <name>: prints the finished SVG on stdout
  local src="$DIR/$1.dot" title alt
  [ -f "$src" ] || die "no source $src"
  title="$(sed -n 's|^// title: *||p' "$src" | head -n 1)"
  alt="$(sed -n 's|^// alt: *||p' "$src" | head -n 1)"
  [ -n "$title" ] || die "$1.dot has no '// title:' line"
  [ -n "$alt" ] || die "$1.dot has no '// alt:' line"
  grep -q '// @style' "$src" || die "$1.dot has no '// @style' line"
  expand < "$src" | dot -Tsvg | awk -v title="$title" -v alt="$alt" -v hash="$(source_hash "$1")" '
    function esc(s) { gsub(/&/, "\\&amp;", s); gsub(/</, "\\&lt;", s); gsub(/>/, "\\&gt;", s); return s }
    # Graphviz writes its version and the node names as comments and titles: neither belongs
    # in a committed image, and the version would change the file without changing the picture.
    incomment { if ($0 ~ /-->[[:space:]]*$/) incomment = 0; next }
    /^<!--/ { if ($0 !~ /-->[[:space:]]*$/) incomment = 1; next }
    /^<!DOCTYPE/ { indoctype = ($0 !~ />[[:space:]]*$/); next }
    indoctype { if ($0 ~ />[[:space:]]*$/) indoctype = 0; next }
    /^<title>.*<\/title>$/ { next }
    /^<svg / && !headed {
      sub(/^<svg /, "<svg role=\"img\" aria-labelledby=\"t d\" data-source=\"sha256:" hash "\" ")
      opening = 1
    }
    # The page background becomes a white card with a thin border and round corners, so the
    # picture has an edge on a white page and a surface on a dark one.
    /^<polygon fill="#ffffff" stroke="transparent" points="/ && !carded {
      pts = $0; sub(/^.*points="/, "", pts); sub(/".*$/, "", pts)
      n = split(pts, pair, " ")
      for (i = 1; i <= n; i++) {
        split(pair[i], xy, ",")
        if (i == 1 || xy[1] < minx) minx = xy[1]; if (i == 1 || xy[1] > maxx) maxx = xy[1]
        if (i == 1 || xy[2] < miny) miny = xy[2]; if (i == 1 || xy[2] > maxy) maxy = xy[2]
      }
      printf "<rect x=\"%.2f\" y=\"%.2f\" width=\"%.2f\" height=\"%.2f\" rx=\"10\" fill=\"#ffffff\" stroke=\"#e2e8f0\" stroke-width=\"1\"/>\n", minx + 0.5, miny + 0.5, maxx - minx - 1, maxy - miny - 1
      carded = 1; next
    }
    { print }
    opening && />[[:space:]]*$/ {
      print "<title id=\"t\">" esc(title) "</title>"
      print "<desc id=\"d\">" esc(alt) "</desc>"
      opening = 0; headed = 1
    }'
}

if [ ${#NAMES[@]} -eq 0 ]; then
  for src in "$DIR"/*.dot; do [ -f "$src" ] && NAMES+=("$(basename "$src" .dot)"); done
fi
[ ${#NAMES[@]} -gt 0 ] || die "no diagram sources in $DIR"

if [ $CHECK -eq 1 ]; then
  stale=0
  for name in "${NAMES[@]}"; do
    svg="$DIR/$name.svg"
    if [ ! -f "$svg" ]; then
      echo "render-diagrams: $name.dot has no image; run ./scripts/render-diagrams.sh" >&2; stale=1; continue
    fi
    recorded="$(sed -n 's/.* data-source="sha256:\([0-9a-f]*\)".*/\1/p' "$svg" | head -n 1)"
    if [ "$recorded" != "$(source_hash "$name")" ]; then
      echo "render-diagrams: $name.svg was not rendered from $name.dot as it is now, or from this style; run ./scripts/render-diagrams.sh" >&2
      stale=1
    fi
  done
  for svg in "$DIR"/*.svg; do
    [ -f "$svg" ] || continue
    [ -f "${svg%.svg}.dot" ] || { echo "render-diagrams: $(basename "$svg") has no source beside it" >&2; stale=1; }
  done
  [ $stale -eq 0 ] && echo "render-diagrams: ${#NAMES[@]} images match their sources"
  exit $stale
fi

command -v dot >/dev/null 2>&1 \
  || die "Graphviz is not installed (the 'dot' program): apt-get install graphviz, or brew install graphviz"

# A page on GitHub shows an image at most about 900 pixels wide and shrinks a wider one,
# text included. 700 points is 933 pixels: above it the small text stops being readable, so
# a wider diagram is refused. Stack it (rankdir=TB), wrap it into rows or split it in two.
MAX_WIDTH_PT=700
failed=0
for name in "${NAMES[@]}"; do
  render "$name" > "$DIR/$name.svg.tmp"
  width="$(sed -n 's/^<svg .* width="\([0-9]*\)pt".*/\1/p' "$DIR/$name.svg.tmp" | head -n 1)"
  if [ "${width:-0}" -gt "$MAX_WIDTH_PT" ]; then
    rm -f "$DIR/$name.svg.tmp"
    echo "render-diagrams: $name is ${width}pt wide and the limit is ${MAX_WIDTH_PT}pt: stack it, wrap it into rows or split it" >&2
    failed=1
    continue
  fi
  mv "$DIR/$name.svg.tmp" "$DIR/$name.svg"
  echo "rendered $name.svg (${width}pt wide)"
done
exit $failed

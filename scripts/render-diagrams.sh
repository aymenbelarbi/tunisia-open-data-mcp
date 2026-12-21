#!/usr/bin/env bash
# Render the documentation's diagrams: every docs/assets/diagrams/<name>.dot becomes <name>.svg.
#
#   ./scripts/render-diagrams.sh            # render all
#   ./scripts/render-diagrams.sh --check    # fail if an image was not rendered from its source as it is now
#   ./scripts/render-diagrams.sh <name>...  # render the named diagrams only
#
# One style for every diagram lives here and in scripts/diagram-finish.py, not in the sources.
# A source says what a thing is. This script turns that into a shape and a size, Graphviz
# places it, and diagram-finish.py draws it in the launch film's colours and typefaces. So one
# diagram cannot drift from the others, and none can drift from the film:
#
#   nodes   kind=actor (a person or their assistant)   kind=program (one of the servers: a red dot)
#           kind=portal (a government portal: a ring)  kind=step (something that happens)
#           kind=decision (a question, drawn as a diamond)
#           kind=ok (a good end: a check mark)   kind=stop (a refusal or a failure: a cross, dashed)
#           kind=doc (a document or a file)   kind=store (a cache or a disk)
#           kind=plain (a caption with no box)
#   edges   kind=no (the path taken when a check fails: dashed)   kind=back (what comes back: dotted)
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
# Rendering needs Graphviz (`dot`, with its pango plugin) and Python 3 with three packages
# (fonttools, brotli, uharfbuzz), because text is drawn as outlines of the film's typefaces.
# The images are committed, so reading the documentation needs none of that, and neither does
# `--check`: an image records the hash of the source, the style and the fonts it was rendered
# from, and `--check` compares that record with them as they are now. It therefore catches a
# source or a style edited without a fresh render. It does not catch an image edited by hand.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$ROOT/docs/assets/diagrams"
FINISH="$ROOT/scripts/diagram-finish.py"
FONTS="$ROOT/docs/assets/launch/film/fonts"
FONT_FILES=("$FONTS/geist-latin-wght-normal.woff2" "$FONTS/geist-mono-latin-wght-normal.woff2")
die() { printf 'render-diagrams: %s\n' "$*" >&2; exit 2; }

CHECK=0
NAMES=()
for arg in "$@"; do
  case "$arg" in
    --check) CHECK=1 ;;
    -h|--help) sed -n '2,43p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) die "unknown option $arg" ;;
    *) NAMES+=("$arg") ;;
  esac
done

# The layout half of the one style: which shape a kind has, how much room it gets, and which
# typeface Graphviz measures it with. The other half, every colour and stroke, is in
# diagram-finish.py, which reads the `class` set here. The two font names are the static
# faces that file cuts from the film's fonts.
SANS='TNDiagramSans'
MONO='TNDiagramMono'
PREAMBLE="  graph [bgcolor=\"#0A0B0D\" pad=\"0.3\" nodesep=\"0.35\" ranksep=\"0.55\" fontname=\"$MONO\" fontsize=\"8.75\" labeljust=\"l\" splines=\"spline\"];
  node  [shape=\"box\" style=\"rounded\" fontname=\"$SANS\" fontsize=\"11\" margin=\"0.18,0.10\"];
  edge  [arrowsize=\"0.6\" fontname=\"$SANS\" fontsize=\"9\"];"

# A node that carries a marker (a dot, a ring, a check mark, a cross) is wider by the
# marker's room, which diagram-finish.py knows as MARK_ROOM: 0.08 inch on each side.
MARKED='margin="0.26,0.10"'

expand() { # stdin: a .dot source; stdout: the same with the style applied
  sed -e "s|^\([[:space:]]*\)// @style[[:space:]]*\$|$(printf '%s' "$PREAMBLE" | sed -e 's/[&|\\]/\\&/g' | awk 'BEGIN{ORS="\\n"} {print}')|" \
      -e 's|<small>|<FONT POINT-SIZE="9.5">|g' -e 's|</small>|</FONT>|g' \
      -e "s|<code>|<FONT FACE=\"$MONO\" POINT-SIZE=\"10\">|g" -e 's|</code>|</FONT>|g' \
      -e 's|kind=actor|class="k-actor"|g' \
      -e "s|kind=program|class=\"k-program\" $MARKED|g" \
      -e "s|kind=portal|class=\"k-portal\" $MARKED|g" \
      -e 's|kind=doc|class="k-doc" shape="note" style="solid"|g' \
      -e 's|kind=store|class="k-store" shape="cylinder" style="solid"|g' \
      -e 's|kind=decision|class="k-decision" shape="diamond" style="solid" margin="0.04,0.06"|g' \
      -e "s|kind=ok|class=\"k-ok\" $MARKED|g" \
      -e "s|kind=stop|class=\"k-stop\" $MARKED|g" \
      -e 's|kind=step|class="k-step"|g' \
      -e 's|kind=group|class="k-group" style="rounded"|g' \
      -e 's|kind=plain|class="k-plain" shape="none" margin="0.07,0.06" width="0" height="0" fontsize="10"|g' \
      -e 's|kind=no|class="k-no"|g' \
      -e 's|kind=back|class="k-back"|g' \
      -e 's|kind=hidden|style="invis"|g'
}

source_hash() { # <name>: the hash of the source, the style and the fonts, which an image records
  { expand < "$DIR/$1.dot"; cat "$FINISH" "${FONT_FILES[@]}"; } | sha256sum | cut -d' ' -f1
}

render() { # <name>: prints the finished SVG on stdout
  local src="$DIR/$1.dot" title alt
  [ -f "$src" ] || die "no source $src"
  title="$(sed -n 's|^// title: *||p' "$src" | head -n 1)"
  alt="$(sed -n 's|^// alt: *||p' "$src" | head -n 1)"
  [ -n "$title" ] || die "$1.dot has no '// title:' line"
  [ -n "$alt" ] || die "$1.dot has no '// alt:' line"
  grep -q '// @style' "$src" || die "$1.dot has no '// @style' line"
  expand < "$src" | dot -Tsvg | python3 "$FINISH" finish "$WORK" "$title" "$alt" "$(source_hash "$1")"
}

[ -f "$FINISH" ] || die "no $FINISH"
for font in "${FONT_FILES[@]}"; do [ -f "$font" ] || die "no font file $font"; done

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
command -v python3 >/dev/null 2>&1 || die "Python 3 is not installed"
python3 -c 'import fontTools, brotli, uharfbuzz' 2>/dev/null \
  || die "rendering needs three Python packages: python3 -m pip install fonttools brotli uharfbuzz"

# Graphviz must measure text with the faces the finisher draws, and with nothing else, so it
# is shown a font directory that holds only those. The probe fails if it measures otherwise.
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
python3 "$FINISH" fonts "$WORK"
export FONTCONFIG_FILE="$WORK/fonts.conf"
python3 "$FINISH" probe "$WORK"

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

#!/usr/bin/env python3
# Give a Graphviz drawing the documentation's look: the launch film's colours and type.
#
# scripts/render-diagrams.sh runs this; nothing else does. Three commands:
#
#   diagram-finish.py fonts <dir>    write the static font files and a fontconfig file to <dir>
#   diagram-finish.py probe <dir>    fail unless Graphviz measures text with those fonts
#   diagram-finish.py finish <dir> <title> <alt> <hash>
#                                    stdin: Graphviz's SVG; stdout: the finished image
#
# Graphviz decides where things go. This file decides how they look, so a source cannot give
# one diagram a colour the others do not have:
#
#   - The palette is the film's (docs/assets/launch/film/film.html): one dark ground, one
#     surface, one hairline, two text inks and one red. The red has one meaning, the same as in
#     the film: the dot that marks one of this project's programs.
#   - Text is drawn as outlines of Geist and Geist Mono, the film's typefaces, so an image looks
#     the same on every machine and needs no font from the reader. The outlines come from
#     docs/assets/launch/film/fonts (SIL Open Font License 1.1, which leaves a picture made with
#     a font free of the licence).
#   - A kind is told by more than a shade: a program carries a red dot, a portal a ring, a good
#     end a check mark and a refusal a cross with a dashed border; a decision is a diamond, a
#     document a folded sheet and a store a cylinder. A path taken when a check fails is dashed,
#     and what comes back is dotted.
#
# An image embedded in a page is not read by a screen reader, so the words live in three other
# places: the <title> and <desc> written here, and the alt text of the page that embeds it.

import math
import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONT_SOURCE = os.path.join(ROOT, "docs", "assets", "launch", "film", "fonts")

# The film's tokens, unchanged.
GROUND = "#0A0B0D"
SURFACE = "#121418"
HAIRLINE = "#2B303A"
INK = "#F2F1EE"
INK_2 = "#A7ACB5"
RED = "#E70013"
# The one colour the film does not name: the second ink at 60% on the ground. Connectors and
# the borders that carry meaning use it, because a line a reader must follow needs 3:1 against
# the ground and the hairline has 1.5:1.
WIRE = "#686C72"

SANS = "TNDiagramSans"
MONO = "TNDiagramMono"
# file written, source file, weight, family, style Graphviz asks for
STATIC = (
    ("sans-400.ttf", "geist-latin-wght-normal.woff2", 400, SANS, "Regular"),
    ("sans-600.ttf", "geist-latin-wght-normal.woff2", 600, SANS, "Bold"),
    ("mono-400.ttf", "geist-mono-latin-wght-normal.woff2", 400, MONO, "Regular"),
)

# A marker sits before the first line of a node. The style in render-diagrams.sh widens such a
# node by half of MARK_ROOM on each side, and the first line moves right by the same half, so
# the marker and the line are centred together.
MARK_ROOM = 11.5
MARK_WIDTH = 6.0
MARKED = {"program": "dot", "portal": "ring", "ok": "check", "stop": "cross"}
BOXES = {None, "actor", "program", "portal", "step", "ok", "stop"}
LINE_HEIGHT = 1.45
# An edge label that touches its own line is moved this far clear of it.
LABEL_CLEARANCE = 4.0
# An edge's label moves at most this far to get clear, and is brought back when further than
# LABEL_FAR from its own line.
LABEL_REACH = 16.0
LABEL_FAR = 7.5
# Height of a capital letter, as a share of the type size.
CAP = 0.71
# How far below Graphviz's baseline a node's words are drawn, as a share of the type size.
OPTICAL_DROP = 0.08
# Graphviz measures text with pango, which works in whole pixels at 96 to the inch.
PANGO_PIXEL = 72.0 / 96.0
NODE_RADIUS = 8
GROUP_RADIUS = 12
CARD_RADIUS = 14

SVG = "{http://www.w3.org/2000/svg}"
NUMBER = re.compile(r"-?\d+(?:\.\d+)?(?:e-?\d+)?")


def die(message):
    sys.stderr.write(f"diagram-finish: {message}\n")
    sys.exit(2)


def num(value, places=2):
    text = f"{value:.{places}f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def escape(text):
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


# ---------------------------------------------------------------------------------------------
# Fonts


def write_fonts(out):
    """Cut the three static faces Graphviz measures with, and point fontconfig at them alone."""
    from fontTools.ttLib import TTFont
    from fontTools.varLib import instancer

    faces = os.path.join(out, "fc")
    os.makedirs(faces, exist_ok=True)
    os.makedirs(os.path.join(out, "cache"), exist_ok=True)
    for name, source, weight, family, style in STATIC:
        path = os.path.join(FONT_SOURCE, source)
        if not os.path.isfile(path):
            die(f"no font file {path}")
        font = instancer.instantiateVariableFont(TTFont(path), {"wght": weight})
        font.flavor = None
        bold = style == "Bold"
        table = font["name"]
        table.names = [
            record
            for record in table.names
            if record.platformID == 3 and record.nameID not in (16, 17, 21, 22, 25)
        ]
        for name_id, value in (
            (1, family),
            (2, style),
            (4, f"{family} {style}"),
            (6, f"{family}-{style}"),
        ):
            table.setName(value, name_id, 3, 1, 0x409)
        os2 = font["OS/2"]
        # The 600 weight answers to "Bold", which is what Graphviz asks for inside <B>.
        os2.usWeightClass = 700 if bold else 400
        os2.fsSelection = (os2.fsSelection & ~0b1100001) | (0b0100000 if bold else 0b1000000)
        font["head"].macStyle = 1 if bold else 0
        if "STAT" in font:
            del font["STAT"]
        # Graphviz takes the distance between two lines of a label from the font. The film sets
        # small text with more air than Geist's own 1.3, so the faces it measures say 1.45,
        # split above and below the baseline as before.
        ascent, descent = round(LINE_HEIGHT * 1005 / 1.3), round(LINE_HEIGHT * 295 / 1.3)
        hhea = font["hhea"]
        hhea.ascent, hhea.descent, hhea.lineGap = ascent, -descent, 0
        os2.sTypoAscender, os2.sTypoDescender, os2.sTypoLineGap = ascent, -descent, 0
        os2.usWinAscent, os2.usWinDescent = ascent, descent
        font.save(os.path.join(faces, name))
    with open(os.path.join(out, "fonts.conf"), "w", encoding="utf-8") as conf:
        conf.write(
            '<?xml version="1.0"?>\n<!DOCTYPE fontconfig SYSTEM "fonts.dtd">\n<fontconfig>\n'
            f"  <dir>{escape(faces)}</dir>\n"
            f"  <cachedir>{escape(os.path.join(out, 'cache'))}</cachedir>\n"
            "</fontconfig>\n"
        )


class Faces:
    """Shapes a run of text and returns its outline, one face per file."""

    def __init__(self, directory):
        self.directory = os.path.join(directory, "fc")
        self.fonts = {}
        self.outlines = {}

    def font(self, name):
        import uharfbuzz as hb

        if name not in self.fonts:
            path = os.path.join(self.directory, name)
            if not os.path.isfile(path):
                die(f"no font file {path}: run the 'fonts' command first")
            self.fonts[name] = hb.Font(hb.Face(hb.Blob.from_file_path(path)))
        return self.fonts[name]

    def glyph(self, name, glyph_id):
        key = (name, glyph_id)
        if key not in self.outlines:
            pen = Outline()
            self.font(name).draw_glyph_with_pen(glyph_id, pen)
            self.outlines[key] = pen.commands
        return self.outlines[key]

    def run(self, name, text):
        """The outline of `text` as a relative path in font units, its advance, and each glyph's."""
        import uharfbuzz as hb

        buffer = hb.Buffer()
        buffer.add_str(text)
        buffer.guess_segment_properties()
        hb.shape(self.font(name), buffer)
        parts = []
        advances = []
        pen_x = 0
        current = start = (0, 0)
        for info, position in zip(buffer.glyph_infos, buffer.glyph_positions):
            if info.codepoint == 0:
                character = text[info.cluster]
                die(
                    f"the diagram fonts have no glyph for {character!r} "
                    f"(U+{ord(character):04X}) in {text!r}: use another character"
                )
            origin_x = pen_x + position.x_offset
            origin_y = position.y_offset
            for command in self.glyph(name, info.codepoint):
                if command[0] == "Z":
                    parts.append("z")
                    current = start
                    continue
                points = [(round(x + origin_x), round(y + origin_y)) for x, y in command[1:]]
                deltas = []
                for x, y in points:
                    deltas += [x - current[0], y - current[1]]
                parts.append(command[0].lower() + " ".join(str(d) for d in deltas).replace(" -", "-"))
                current = points[-1]
                if command[0] == "M":
                    start = current
            pen_x += position.x_advance
            advances.append(position.x_advance)
        return "".join(parts), pen_x, advances


class Outline:
    """Collects the drawing commands of one glyph."""

    def __init__(self):
        self.commands = []

    def moveTo(self, point):
        self.commands.append(("M", point))

    def lineTo(self, point):
        self.commands.append(("L", point))

    def qCurveTo(self, control, point):
        self.commands.append(("Q", control, point))

    def curveTo(self, first, second, point):
        self.commands.append(("C", first, second, point))

    def closePath(self):
        self.commands.append(("Z",))

    def endPath(self):
        pass


def face_file(family, bold):
    if family == MONO:
        return "mono-400.ttf"
    if family == SANS:
        return "sans-600.ttf" if bold else "sans-400.ttf"
    die(
        f"a label asks for the font {family!r}: a diagram uses the two the style names, "
        "through <B>, <small> and <code>"
    )


def probe(out):
    """Graphviz must measure with the faces written by `fonts`, or text would not fit its box."""
    faces = Faces(out)
    sample = "Hamburgefonstiv 0123"
    for family, bold in ((SANS, False), (SANS, True), (MONO, False)):
        label = f"<B>{sample}</B>" if bold else sample
        graph = (
            f'digraph probe {{ a [shape=box margin=0 fontname="{family}" fontsize=100 '
            f"label=<{label}>]; }}"
        )
        try:
            plain = subprocess.run(
                ["dot", "-Tplain"], input=graph, capture_output=True, text=True, check=True
            ).stdout
        except (OSError, subprocess.CalledProcessError) as error:
            die(f"Graphviz did not run: {error}")
        measured = next(
            (float(line.split()[4]) * 72 for line in plain.splitlines() if line.startswith("node ")),
            None,
        )
        _, advance, _ = faces.run(face_file(family, bold), sample)
        expected = advance * 100 / 1000
        if measured is None or abs(measured - expected) > expected * 0.02:
            die(
                f"Graphviz measures {family}{' bold' if bold else ''} text as {measured} points "
                f"wide where the font says {expected:.1f}: it is not using the diagram fonts. "
                "Graphviz needs its pango plugin (the 'graphviz' package of a distribution has it)."
            )


# ---------------------------------------------------------------------------------------------
# Drawing


def kind_of(element):
    return next((name[2:] for name in element.get("class", "").split() if name.startswith("k-")), None)


def points_of(element):
    source = element.get("d") if element.tag == SVG + "path" else element.get("points", "")
    values = [float(v) for v in NUMBER.findall(source or "")]
    return list(zip(values[0::2], values[1::2]))


def box_of(points):
    xs = [x for x, _ in points]
    ys = [y for _, y in points]
    return min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys)


def rect(points, radius, fill, stroke, dash=None):
    x, y, width, height = box_of(points)
    radius = min(radius, width / 2, height / 2)
    extra = f' stroke-dasharray="{dash}"' if dash else ""
    return (
        f'<rect x="{num(x)}" y="{num(y)}" width="{num(width)}" height="{num(height)}" '
        f'rx="{num(radius)}" fill="{fill}" stroke="{stroke}"{extra}/>'
    )


def text_runs(group):
    runs = []
    for element in group.iter(SVG + "text"):
        runs.append(
            {
                "text": element.text or "",
                "x": float(element.get("x")),
                "y": float(element.get("y")),
                "anchor": element.get("text-anchor", "start"),
                "family": element.get("font-family", ""),
                "bold": element.get("font-weight") == "bold",
                "size": float(element.get("font-size", "14")),
            }
        )
    return runs


def reserved_width(advances, size):
    """The width Graphviz kept for a run.

    Pango rounds each glyph's advance to a whole pixel. At nine points that is up to five per
    cent away from the font's own advance, in either direction, so a run drawn at its true
    width can be wider than the room the layout left for it.
    """
    return sum(math.floor(advance * size / 1000 / PANGO_PIXEL + 0.5) for advance in advances) * PANGO_PIXEL


def draw_run(faces, run, fill, dx=0.0, dy=0.0):
    """One run as a path; returns the element and the run's left and right edge."""
    data, advance, advances = faces.run(face_file(run["family"], run["bold"]), run["text"])
    scale = run["size"] / 1000
    width = advance * scale
    room = reserved_width(advances, run["size"])
    if 0 < room < width:
        # Never wider than the room the layout kept: drawn a hair smaller instead.
        fit = max(room / width, 0.94)
        scale *= fit
        width *= fit
    left = run["x"] + dx
    if run["anchor"] == "middle":
        left -= width / 2
    elif run["anchor"] == "end":
        left -= width
    element = ""
    if data:
        element = (
            f'<path fill="{fill}" transform="translate({num(left)} {num(run["y"] + dy)}) '
            f'scale({num(scale, 5)} {num(-scale, 5)})" d="{data}"/>'
        )
    return element, left, left + width


def marker(shape, x, y):
    """A marker centred on (x, y)."""
    if shape == "dot":
        return (
            f'<circle cx="{num(x)}" cy="{num(y)}" r="5" fill="{RED}" fill-opacity="0.22"/>'
            f'<circle cx="{num(x)}" cy="{num(y)}" r="2.6" fill="{RED}"/>'
        )
    if shape == "ring":
        return f'<circle cx="{num(x)}" cy="{num(y)}" r="2.5" fill="none" stroke="{INK_2}" stroke-width="1.1"/>'
    if shape == "check":
        return (
            f'<path fill="none" stroke="{INK}" stroke-width="1.4" stroke-linecap="round" '
            f'stroke-linejoin="round" d="M{num(x - 3)} {num(y + 0.3)}l2.1 2.2 4-4.8"/>'
        )
    return (
        f'<path fill="none" stroke="{INK_2}" stroke-width="1.3" stroke-linecap="round" '
        f'd="M{num(x - 2.4)} {num(y - 2.4)}l4.8 4.8M{num(x + 2.4)} {num(y - 2.4)}l-4.8 4.8"/>'
    )


def node_ink(kind, run):
    """Names and questions in the first ink; second lines and captions in the second."""
    if run["family"] == MONO or run["bold"]:
        return INK
    if kind == "plain" or run["size"] < 10:
        return INK_2
    return INK


def draw_node(faces, group, out, plan):
    kind = kind_of(group)
    name = group.findtext(SVG + "title") or ""
    shapes = [e for e in group if e.tag in (SVG + "path", SVG + "polygon", SVG + "polyline", SVG + "ellipse")]
    if kind in BOXES and shapes:
        if kind == "stop":
            out.append(rect(points_of(shapes[0]), NODE_RADIUS, "none", WIRE, "3 3"))
        else:
            out.append(rect(points_of(shapes[0]), NODE_RADIUS, SURFACE, HAIRLINE))
    elif kind == "decision" and shapes:
        out.append(
            f'<polygon points="{shapes[0].get("points")}" fill="none" stroke="{WIRE}" stroke-linejoin="round"/>'
        )
    else:
        # A folded sheet, a cylinder, or any shape a source asks for by name.
        for index, shape in enumerate(shapes):
            tag = shape.tag[len(SVG):]
            geometry = "d" if tag == "path" else "points"
            filled = index == 0 and tag != "polyline"
            if tag == "ellipse":
                where = " ".join(f'{name_}="{shape.get(name_)}"' for name_ in ("cx", "cy", "rx", "ry"))
            else:
                where = f'{geometry}="{shape.get(geometry)}"'
            out.append(
                f'<{tag} {where} fill="{SURFACE if filled else "none"}" stroke="{WIRE}" '
                'stroke-linejoin="round"/>'
            )

    runs = text_runs(group)
    if not runs:
        return
    # Graphviz centres a line on its small letters, which leaves a word with capitals looking
    # high in its box. A twelfth of the type size lower, it sits level.
    drop = runs[0]["size"] * OPTICAL_DROP if shapes else 0.0
    if kind == "store" and len(shapes) > 1:
        # Graphviz centres the text on the whole cylinder. The rim takes the top of it, so the
        # words sit high in the body that is left: move them down by half the rim.
        rim = max(y for _, y in points_of(shapes[1])) - min(y for _, y in points_of(shapes[0]))
        drop += rim / 2
    first_line = min(run["y"] for run in runs)
    shape = MARKED.get(kind)
    shift = MARK_ROOM / 2 if shape else 0.0
    edges = []
    spans = []
    for run in runs:
        on_first = shape is not None and run["y"] == first_line
        element, left, right = draw_run(faces, run, node_ink(kind, run), shift if on_first else 0.0, drop)
        if element:
            out.append(element)
        if on_first:
            edges.append((left, run["size"]))
        spans.append((left, right, run["y"] + drop, run["size"], run["text"]))
    if shape and edges:
        left, size = min(edges)
        # Level with the middle of the lowercase letters, as the dot before a name in the film.
        out.append(marker(shape, left - (MARK_ROOM - MARK_WIDTH) - MARK_WIDTH / 2, first_line + drop - size * 0.265))
        spans.append((left - MARK_ROOM, left, first_line + drop, size, "its marker"))
    must_fit(name, plan["nodes"].get(name), spans)


def must_fit(name, node, spans):
    """Refuse a picture whose words leave their shape: the layout and the drawing disagree."""
    if not node or node["kind"] == "plain":
        return
    x0, y0, x1, y1 = node["box"]
    for left, right, baseline, size, text in spans:
        top, bottom = baseline - size * CAP, baseline + size * 0.1
        if node["kind"] == "decision":
            cx, cy, a, b = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2
            worst = max(abs(x - cx) / a + abs(y - cy) / b for x in (left, right) for y in (top, bottom))
            if worst > 0.97:
                die(
                    f"node {name}: {text!r} does not fit inside its diamond. Break the question "
                    "into lines of similar length, or shorten it."
                )
        elif left < x0 + 1.5 or right > x1 - 1.5 or top < y0 + 1 or bottom > y1 - 1:
            die(f"node {name}: {text!r} does not fit inside its shape. Break the line or shorten it.")


def draw_group(faces, group, out, labels):
    """The frame now; the label last, on a patch of ground, so no line runs through its words."""
    shapes = [e for e in group if e.tag in (SVG + "path", SVG + "polygon")]
    frame = None
    if shapes:
        frame = box_of(points_of(shapes[0]))
        out.append(rect(points_of(shapes[0]), GROUP_RADIUS, "none", HAIRLINE))
    for run in text_runs(group):
        element, left, right = draw_run(faces, run, INK_2)
        if element:
            # As tall as the letters and no taller, and clear of the frame's corners.
            top = run["y"] - run["size"] * 0.8
            x0, x1 = left - 3, right + 3
            if frame:
                x0, x1 = max(x0, frame[0] + 2.5), min(x1, frame[0] + frame[2] - 2.5)
            labels.append(
                f'<rect x="{num(x0)}" y="{num(top)}" width="{num(x1 - x0)}" '
                f'height="{num(run["size"] * 1.08)}" fill="{GROUND}"/>'
            )
            labels.append(element)


# ---------------------------------------------------------------------------------------------
# Geometry: where an edge ends, and where its label may sit


def curve_points(path, steps=12):
    """Points along an edge as Graphviz writes it: a move, then cubic segments."""
    points = points_of(path)
    if len(points) < 4:
        return points
    sampled = [points[0]]
    for index in range(1, len(points) - 2, 3):
        p0, p1, p2, p3 = points[index - 1], points[index], points[index + 1], points[index + 2]
        for step in range(1, steps + 1):
            t = step / steps
            a, b, c, d = (1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3
            sampled.append(
                (a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0], a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1])
            )
    return sampled


def border(polygon, step=2.0):
    """Points along a closed outline, close enough together that a label cannot slip between."""
    points = []
    for (x0, y0), (x1, y1) in zip(polygon, polygon[1:] + polygon[:1]):
        count = max(1, int(math.hypot(x1 - x0, y1 - y0) / step))
        points += [(x0 + (x1 - x0) * i / count, y0 + (y1 - y0) * i / count) for i in range(count)]
    return points


def within(polygon, x, y):
    hit = False
    for (x0, y0), (x1, y1) in zip(polygon, polygon[1:] + polygon[:1]):
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            hit = not hit
    return hit


def corners(box):
    x0, y0, x1, y1 = box
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def words_box(faces, runs):
    """The box around the letters of some runs: (left, top, right, bottom)."""
    spans = [draw_run(faces, run, INK)[1:] for run in runs]
    return (
        min(left for left, _ in spans),
        min(run["y"] - run["size"] * CAP for run in runs),
        max(right for _, right in spans),
        max(run["y"] + run["size"] * 0.22 for run in runs),
    )


def survey(faces, graph):
    """Read the whole drawing before any of it is drawn.

    An edge needs the shape of the node it ends on, and its label needs to know everything it
    must stay clear of: every line, arrowhead, node, frame and other label.
    """
    plan = {"nodes": {}, "lines": {}, "walls": [], "solids": [], "labels": {}, "card": None}
    for child in graph:
        if child.tag == SVG + "polygon" and plan["card"] is None:
            x, y, width, height = box_of(points_of(child))
            plan["card"] = (x, y, x + width, y + height)
        if child.tag != SVG + "g":
            continue
        classes = child.get("class", "").split()
        runs = text_runs(child)
        if "node" in classes:
            kind = kind_of(child)
            shapes = [e for e in child if e.tag in (SVG + "path", SVG + "polygon", SVG + "ellipse")]
            if shapes and shapes[0].tag != SVG + "ellipse":
                points = points_of(shapes[0])
                x, y, width, height = box_of(points)
                box = (x, y, x + width, y + height)
                outline = points[:-1] if kind == "decision" and len(points) > 3 else corners(box)
            elif runs:
                box = words_box(faces, runs)
                outline = corners(box)
            else:
                continue
            radius = min(NODE_RADIUS, (box[2] - box[0]) / 2, (box[3] - box[1]) / 2) if kind in BOXES and shapes else 0.0
            plan["nodes"][child.findtext(SVG + "title") or ""] = {"kind": kind, "box": box, "radius": radius}
            plan["walls"] += border(outline)
            plan["solids"].append(outline)
        elif "edge" in classes:
            points = []
            for element in child:
                if element.tag == SVG + "path":
                    points += curve_points(element, 24)
                elif element.tag == SVG + "polygon":
                    points += border(points_of(element)[:-1], 1.0)
            plan["lines"][id(child)] = points
            plan["walls"] += points
            if runs:
                plan["labels"][id(child)] = words_box(faces, runs)
        elif "cluster" in classes:
            shapes = [e for e in child if e.tag in (SVG + "path", SVG + "polygon")]
            if shapes:
                x, y, width, height = box_of(points_of(shapes[0]))
                plan["walls"] += border(corners((x, y, x + width, y + height)))
            if runs:
                plan["labels"][id(child)] = words_box(faces, runs)
    return plan


def place_label(key, plan):
    """How far to move an edge's label from where Graphviz set it: (dx, dy).

    Graphviz sets a label flush against its line, sometimes far from it, and sometimes in the
    wedge between two lines where it could belong to either. The label is moved the shortest
    way that leaves it clear of every line, node, frame and other label; one that sits far from
    its own line is brought back beside it; and one that another line passes as close as its
    own is tried on the other side of its own line.
    """
    box = plan["labels"][key]
    own = plan["lines"].get(key, [])
    reach = 90.0
    close = lambda p: box[0] - reach < p[0] < box[2] + reach and box[1] - reach < p[1] < box[3] + reach
    near = [p for p in plan["walls"] if close(p)]
    rivals = [p for name, points in plan["lines"].items() if name != key for p in points if close(p)]
    others = [other for name, other in plan["labels"].items() if name != key]
    card = plan["card"]

    def clear(dx, dy, walls):
        x0, y0, x1, y1 = box[0] + dx, box[1] + dy, box[2] + dx, box[3] + dy
        if card and (x0 < card[0] + 6 or y0 < card[1] + 6 or x1 > card[2] - 6 or y1 > card[3] - 6):
            return False
        gap = LABEL_CLEARANCE
        if any(x0 - gap < x < x1 + gap and y0 - gap < y < y1 + gap for x, y in walls):
            return False
        if any(x0 - gap < ox1 and ox0 < x1 + gap and y0 - gap < oy1 and oy0 < y1 + gap for ox0, oy0, ox1, oy1 in others):
            return False
        probes = corners((x0, y0, x1, y1)) + [((x0 + x1) / 2, (y0 + y1) / 2)]
        return not any(within(solid, x, y) for solid in plan["solids"] for x, y in probes)

    def gap_to(points, dx, dy):
        """The gap from the moved label to the nearest of some points, and the way there."""
        x0, y0, x1, y1 = box[0] + dx, box[1] + dy, box[2] + dx, box[3] + dy
        best = None
        for x, y in points:
            gx = x - x1 if x > x1 else (x - x0 if x < x0 else 0.0)
            gy = y - y1 if y > y1 else (y - y0 if y < y0 else 0.0)
            gap = math.hypot(gx, gy)
            if best is None or gap < best[0]:
                best = (gap, gx, gy)
        return best

    def centre(dx, dy):
        return (box[0] + box[2]) / 2 + dx, (box[1] + box[3]) / 2 + dy

    def settle(dx, dy, walls):
        """From a starting place: get clear by the shortest move, then come in beside the line."""
        if not clear(dx, dy, walls):
            centre_x, centre_y = centre(dx, dy)
            away_x = away_y = 1.0
            if own:
                line_x, line_y = min(own, key=lambda p: math.hypot(p[0] - centre_x, p[1] - centre_y))
                away_x = 1.0 if centre_x >= line_x else -1.0
                away_y = 1.0 if centre_y >= line_y else -1.0
            found = None
            for step in range(1, int(LABEL_REACH * 2) + 1):
                size = step * 0.5
                for mx, my in ((away_x * size, 0.0), (0.0, away_y * size), (-away_x * size, 0.0), (0.0, -away_y * size)):
                    if clear(dx + mx, dy + my, walls):
                        found = (dx + mx, dy + my)
                        break
                if found:
                    break
            if found is None:
                return None
            dx, dy = found
        if own and gap_to(own, dx, dy)[0] > LABEL_FAR:
            # Beside a slanted line the nearest point changes as the label moves: come in by steps.
            for _ in range(6):
                gap, gx, gy = gap_to(own, dx, dy)
                if gap <= LABEL_CLEARANCE + 2.5:
                    break
                step = next(
                    (
                        (dx + gx * pull, dy + gy * pull)
                        for pull in (share * (gap - LABEL_CLEARANCE - 1.5) / gap for share in (1.0, 0.6, 0.3))
                        if clear(dx + gx * pull, dy + gy * pull, walls)
                    ),
                    None,
                )
                if step is None:
                    break
                dx, dy = step
        return dx, dy

    choice = settle(0.0, 0.0, near)
    if choice is None:
        # Nowhere near is clear of everything: stand clear of its own line at least.
        choice = settle(0.0, 0.0, own) or (0.0, 0.0)
    if own and rivals:
        mine, theirs = gap_to(own, *choice)[0], gap_to(rivals, *choice)[0]
        if theirs < max(2.5 * mine, mine + 8.0):
            # Another line passes about as close as its own. Try the other side of its own line.
            centre_x, centre_y = centre(*choice)
            line_x, line_y = min(own, key=lambda p: math.hypot(p[0] - centre_x, p[1] - centre_y))
            flipped = settle(choice[0] + 2 * (line_x - centre_x), choice[1] + 2 * (line_y - centre_y), near)
            if flipped:
                mine_there, theirs_there = gap_to(own, *flipped)[0], gap_to(rivals, *flipped)[0]
                if mine_there <= LABEL_CLEARANCE + 3.0 and theirs_there >= theirs + 3.0 and theirs_there >= 2.0 * mine_there:
                    choice = flipped
    dx, dy = choice
    plan["labels"][key] = (box[0] + dx, box[1] + dy, box[2] + dx, box[3] + dy)
    return dx, dy


def into_corner(point, heading, node):
    """How much further an edge must run, from `point` along `heading`, to meet a rounded corner.

    Graphviz ends an edge on the node's rectangle. Where that is on a corner, the border that is
    drawn curves away, and the edge would stop short of it by up to four tenths of the radius.
    """
    if not node or not node["radius"]:
        return 0.0, 0.0
    x0, y0, x1, y1 = node["box"]
    radius = node["radius"]
    x, y = point
    if not (x0 - 1 <= x <= x1 + 1 and y0 - 1 <= y <= y1 + 1):
        return 0.0, 0.0
    if x0 + radius <= x <= x1 - radius or y0 + radius <= y <= y1 - radius:
        return 0.0, 0.0
    centre_x = x0 + radius if x < x0 + radius else x1 - radius
    centre_y = y0 + radius if y < y0 + radius else y1 - radius
    off_x, off_y = x - centre_x, y - centre_y
    distance = math.hypot(off_x, off_y)
    if distance <= radius + 0.2:
        return 0.0, 0.0
    along = off_x * heading[0] + off_y * heading[1]
    under = along * along - (distance * distance - radius * radius)
    if under >= 0:
        length = -along - math.sqrt(under)
        if 0 < length <= radius:
            return heading[0] * length, heading[1] * length
    # The edge would pass the corner by: go straight to the border.
    return -off_x / distance * (distance - radius), -off_y / distance * (distance - radius)


def unit(from_point, to_point):
    dx, dy = to_point[0] - from_point[0], to_point[1] - from_point[1]
    length = math.hypot(dx, dy)
    return (dx / length, dy / length) if length else (0.0, 0.0)


def draw_edge(faces, group, out, plan):
    kind = kind_of(group)
    line = ""
    if kind == "no":
        line = ' stroke-dasharray="4 3"'
    elif kind == "back":
        line = ' stroke-dasharray="0.1 3.2" stroke-linecap="round"'
    ends = [part.split(":")[0] for part in (group.findtext(SVG + "title") or "").split("->")]
    tail = plan["nodes"].get(ends[0]) if len(ends) == 2 else None
    head = plan["nodes"].get(ends[1]) if len(ends) == 2 else None
    paths = [e for e in group if e.tag == SVG + "path"]
    arrows = [points_of(e)[:-1] for e in group if e.tag == SVG + "polygon"]
    moved = [(0.0, 0.0)] * len(arrows)
    for path in paths:
        points = points_of(path)
        data = path.get("d")
        if len(points) >= 2 and data.startswith("M"):
            sampled = curve_points(path, 8)
            for at_start in (True, False):
                end = points[0] if at_start else points[-1]
                node = tail if at_start else head
                # An arrowhead here is the one whose base is at this end of the path.
                index = next(
                    (i for i, arrow in enumerate(arrows) if min(math.hypot(x - end[0], y - end[1]) for x, y in arrow) < 1.5
                     or math.hypot(sum(x for x, _ in arrow) / len(arrow) - end[0], sum(y for _, y in arrow) / len(arrow) - end[1]) < 6),
                    None,
                )
                if index is not None:
                    tip = max(arrows[index], key=lambda p: math.hypot(p[0] - end[0], p[1] - end[1]))
                    dx, dy = into_corner(tip, unit(end, tip), node)
                    moved[index] = (dx, dy)
                else:
                    inner = next((p for p in (sampled[1:] if at_start else sampled[-2::-1]) if math.hypot(p[0] - end[0], p[1] - end[1]) > 0.5), end)
                    dx, dy = into_corner(end, unit(inner, end), node)
                if dx or dy:
                    there = f"{num(end[0] + dx)},{num(end[1] + dy)}"
                    data = f"M{there}L{data[1:]}" if at_start else f"{data}L{there}"
        out.append(f'<path d="{data}" fill="none" stroke="{WIRE}" stroke-width="1.1"{line}/>')
    for arrow, (dx, dy) in zip(arrows, moved):
        where = " ".join(f"{num(x + dx)},{num(y + dy)}" for x, y in arrow)
        out.append(f'<polygon points="{where}" fill="{WIRE}" stroke="{WIRE}" stroke-linejoin="round"/>')
    runs = text_runs(group)
    if runs:
        dx, dy = place_label(id(group), plan)
        for run in runs:
            element, _, _ = draw_run(faces, run, INK if run["family"] == MONO else INK_2, dx, dy)
            if element:
                out.append(element)


def finish(directory, title, alt, digest):
    faces = Faces(directory)
    root = ET.parse(sys.stdin).getroot()
    graph = root.find(SVG + "g")
    if graph is None:
        die("Graphviz wrote no drawing")
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="t d" '
        f'data-source="sha256:{digest}" width="{root.get("width")}" height="{root.get("height")}" '
        f'viewBox="{root.get("viewBox")}">',
        f'<title id="t">{escape(title)}</title>',
        f'<desc id="d">{escape(alt)}</desc>',
        f'<g transform="{graph.get("transform")}">',
    ]
    plan = survey(faces, graph)
    carded = False
    labels = []
    for child in graph:
        if child.tag == SVG + "polygon" and not carded:
            # The page behind the drawing becomes a dark card with a hairline edge, so the
            # picture is a panel on a light page and has an edge on a dark one.
            x, y, width, height = box_of(points_of(child))
            out.append(
                f'<rect x="{num(x + 0.5)}" y="{num(y + 0.5)}" width="{num(width - 1)}" '
                f'height="{num(height - 1)}" rx="{CARD_RADIUS}" fill="{GROUND}" stroke="{HAIRLINE}"/>'
            )
            carded = True
        elif child.tag == SVG + "g":
            classes = child.get("class", "").split()
            if "cluster" in classes:
                draw_group(faces, child, out, labels)
            elif "node" in classes:
                draw_node(faces, child, out, plan)
            elif "edge" in classes:
                draw_edge(faces, child, out, plan)
    if not carded:
        die("Graphviz drew no page behind the drawing")
    out += labels + ["</g>", "</svg>"]
    sys.stdout.write("\n".join(out) + "\n")


def main(arguments):
    if len(arguments) == 2 and arguments[0] == "fonts":
        write_fonts(arguments[1])
    elif len(arguments) == 2 and arguments[0] == "probe":
        probe(arguments[1])
    elif len(arguments) == 5 and arguments[0] == "finish":
        finish(*arguments[1:])
    else:
        die("usage: diagram-finish.py fonts <dir> | probe <dir> | finish <dir> <title> <alt> <hash>")


if __name__ == "__main__":
    main(sys.argv[1:])

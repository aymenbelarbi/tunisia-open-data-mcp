#!/usr/bin/env python3
"""Record the bytes of the publishers' grids that the tests read (#756, #776).

    python3 scripts/record-grid-parts.py serve WORK &
    VIA=http://127.0.0.1:9000 cargo run -p tn-geo-server --example grid_values > WORK/values.txt
    python3 scripts/record-grid-parts.py keep WORK

The five use cases of `get_geographic_evidence` have recordings of their own, made the same way in
another WORK:

    VIA=http://127.0.0.1:9000 cargo run -p tn-geo-server --example grid_values -- \\
        cases fixtures/geo/use-cases.json > WORK/values.txt
    python3 scripts/record-grid-parts.py keep WORK use-case-parts

`serve` stands between the program and the publishers. It asks each publisher for exactly what the
program asked for and keeps the answer in the folder WORK, which is outside the repository. What is
there already is not asked for again.

`keep` writes `fixtures/geo/grid-parts/`, or the folder beside it that is named, from that folder. An answer is up to two megabytes and a
test looks at one cell, so it is cut. Of a header and an index, only the entries that are read stay;
of a block, only the rows that hold a test point, and it is compressed again the way it was. The
rest is zeros, which are not written down. `index.json` says for each answer where it is from, when
it was read, the checksum of what the publisher sent, and whether it was cut. Compare the values
with the publishers' own files first: `scripts/check-grids.py`.

`keep` needs rasterio and imagecodecs; `serve` needs Python alone.
"""

import hashlib
import http.server
import json
import pathlib
import re
import sys
import threading
import time
import tomllib
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
KEPT = ROOT / "fixtures/geo"
TABLE = ROOT / "crates/tn-geo-server/resources/grids.toml"
AGENT = "geo-research-probe/1.0"
PORT = 9000
# A block below this size is kept as it came.
SMALL = 24 * 1024
LOCK = threading.Lock()
# What the program looks at in each file, for `keep`.
LOOKED = {}


# ------------------------------------------------------------------------------------- serve


def templates():
    """The layer, the host and the paths of each measure, as a pattern."""
    table = tomllib.loads(TABLE.read_text(encoding="utf-8"))
    for layer in table["layer"]:
        for measure in layer["measure"]:
            host, path = measure["url"].removeprefix("https://").split("/", 1)
            pattern = re.sub(r"\\\{[a-z]+(:\d)?\\\}", "[-0-9.A-Z]+", re.escape("/" + path))
            yield layer["id"], host, re.compile(pattern)


def answers(work):
    index = work / "index.json"
    return json.loads(index.read_text(encoding="utf-8")) if index.exists() else []


def ask(work, known, path, span):
    """Ask the publisher, and keep what it answers."""
    layer, host = next((l, h) for l, h, pattern in known if pattern.fullmatch(path))
    headers = {"User-Agent": AGENT}
    if span:
        headers["Range"] = f"bytes={span}"
    request = urllib.request.Request(f"https://{host}{path}", headers=headers)
    started = time.monotonic()
    try:
        with urllib.request.urlopen(request, timeout=120) as answer:
            status, got, body = answer.status, answer.headers, answer.read()
    except urllib.error.HTTPError as error:
        status, got, body = error.code, {}, b""
    seconds = round(time.monotonic() - started, 3)
    with LOCK:
        entries = answers(work)
        entry = {
            "layer": layer,
            "host": host,
            "path": path,
            "range": span,
            "status": status,
            "content_range": got.get("Content-Range"),
            "content_type": got.get("Content-Type"),
            "etag": got.get("ETag"),
            "last_modified": got.get("Last-Modified"),
            "bytes": len(body),
            "sha256": hashlib.sha256(body).hexdigest(),
            "read_on": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "seconds": seconds,
            "file": f"{len(entries) + 1:04}.bin",
        }
        (work / entry["file"]).write_bytes(body)
        entries.append(entry)
        (work / "index.json").write_text(json.dumps(entries, indent=1), encoding="utf-8")
    return entry


def serve(work):
    work.mkdir(parents=True, exist_ok=True)
    known = list(templates())

    class Between(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self):
            span = (self.headers.get("Range") or "").removeprefix("bytes=") or None
            with LOCK:
                held = [e for e in answers(work) if (e["path"], e["range"]) == (self.path, span)]
            entry = held[0] if held else ask(work, known, self.path, span)
            self.send_response(entry["status"])
            for name in ["Content-Range", "Content-Type", "ETag", "Last-Modified"]:
                if value := entry[name.lower().replace("-", "_")]:
                    self.send_header(name, value)
            self.send_header("Content-Length", str(entry["bytes"]))
            self.end_headers()
            self.wfile.write((work / entry["file"]).read_bytes())

        def log_message(self, *_):
            pass

    http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Between).serve_forever()


# -------------------------------------------------------------------------------------- keep


def squeezed(raw, codec):
    import imagecodecs

    if codec in ("deflate", "adobe_deflate"):
        return imagecodecs.zlib_encode(raw, level=9)
    if codec == "lzw":
        return imagecodecs.lzw_encode(raw)
    raise SystemExit(f"no codec for {codec}")


def opened(block, codec, length):
    import imagecodecs

    decode = {
        "deflate": imagecodecs.zlib_decode,
        "lzw": imagecodecs.lzw_decode,
    }[codec]
    return bytes(decode(block, out=length))


def cut_block(body, codec, rows, row_bytes, count):
    """The block with nothing but the rows that a test looks at."""
    if len(body) < SMALL:
        return body
    raw = opened(body, codec, row_bytes * count)
    lean = bytearray(len(raw))
    for row in rows:
        at = row * row_bytes
        lean[at : at + row_bytes] = raw[at : at + row_bytes]
    small = squeezed(bytes(lean), codec)
    if len(small) > len(body):
        return body
    # Zeros behind it, where its codec does not look.
    return small + bytes(len(body) - len(small))


def places_of(work):
    """Where the values are: for each address, the points that were read there and the band."""
    table = tomllib.loads(TABLE.read_text(encoding="utf-8"))
    bands = {
        (layer["id"], measure["name"]): measure.get("value", 1)
        for layer in table["layer"]
        for measure in layer["measure"]
    }
    found = {}
    for line in (work / "values.txt").read_text(encoding="utf-8").splitlines():
        if line.startswith("{"):
            value = json.loads(line)
            band = bands[value["layer"], value["measure"]]
            found.setdefault(value["address"], set()).add(
                (value["longitude"], value["latitude"], band)
            )
    return found


def entries_of(parts):
    """The entries of a file's header: for each tag, the width of its numbers and where they are.

    `parts` are the answers that were recorded for the file: where each begins, and its bytes.
    """

    def number(at, length):
        for first, body in parts:
            if first <= at and at + length <= first + len(body):
                return int.from_bytes(body[at - first : at - first + length], "little")
        raise SystemExit(f"byte {at} of a header was not recorded")

    if number(0, 2) != int.from_bytes(b"II", "little"):
        raise SystemExit("a file with its larger digits first: teach this script to read it")

    wide = number(2, 2) == 43
    table, counted, each, room = (
        (number(8, 8), 8, 20, 8) if wide else (number(4, 4), 2, 12, 4)
    )
    sizes = {3: 2, 4: 4, 5: 8, 8: 2, 9: 4, 10: 8, 11: 4, 12: 8, 13: 4, 16: 8, 17: 8, 18: 8}
    count = number(table, counted)
    spans, tags = [(0, 16), (table, counted + count * each)], {}
    for at in range(table + counted, table + counted + count * each, each):
        size = sizes.get(number(at + 2, 2), 1)
        length = size * number(at + 4, each - 4 - room)
        place = at + each - room
        tags[number(at, 2)] = (size, place if length <= room else number(place, room), length)
    return spans, tags


def used(grid, parts, points):
    """What the program looks at in a file: the stretches of its header and its index, and for
    each block that holds a point the rows to keep."""
    import numpy
    import rasterio.warp

    spans, tags = entries_of(parts)
    lists = [tags.get(324) or tags[273], tags.get(325) or tags[279]]
    spans += [(at, length) for size, at, length in tags.values() if (size, at, length) not in lists]
    height, width = grid.block_shapes[0]
    across, down = -(-grid.width // width), -(-grid.height // height)
    together = grid.interleaving is None or grid.interleaving.name.lower() == "pixel"
    row_bytes = width * numpy.dtype(grid.dtypes[0]).itemsize * (grid.count if together else 1)
    blocks = {}
    for longitude, latitude, band in points:
        [x], [y] = rasterio.warp.transform("EPSG:4326", grid.crs, [longitude], [latitude])
        row, column = grid.index(x, y)
        if not (0 <= row < grid.height and 0 <= column < grid.width):
            continue
        plane = 0 if together else band - 1
        number = (plane * down + row // height) * across + column // width
        spans += [(at + number * size, size) for size, at, _ in lists]
        where = [
            grid.get_tag_item(f"BLOCK_{what}_{column // width}_{row // height}", "TIFF", plane + 1)
            for what in ("OFFSET", "SIZE")
        ]
        if not where[0]:
            continue
        # The last strip of a file can be shorter than the others; a tile never is.
        tiled = 324 in tags
        count = height if tiled else min(height, grid.height - row // height * height)
        rows = blocks.setdefault(tuple(map(int, where)), (set(), row_bytes, count))[0]
        rows.add(row % height)
    return spans, blocks


def pieces(body):
    """The stretches of `body` that are not a long run of zeros: where each is, and its bytes."""
    found, at = [], 0
    for gap in re.finditer(rb"\0{64,}", body):
        if gap.start() > at:
            found.append((at, body[at : gap.start()]))
        at = gap.end()
    if at < len(body):
        found.append((at, body[at:]))
    return found


def leaner(entry, body, heads, points):
    """The same answer without what no test looks at."""
    import rasterio

    address = f"https://{entry['host']}{entry['path']}"
    if entry["status"] not in (200, 206) or address not in heads:
        return body
    whole = entry["range"] is None
    if address not in LOOKED:
        where = rasterio.MemoryFile(body).open() if whole else rasterio.open(f"/vsicurl/{address}")
        with where as grid:
            codec = grid.compression.name
            LOOKED[address] = (codec, *used(grid, heads[address], points.get(address, [])))
    codec, spans, blocks = LOOKED[address]
    first = 0 if whole else int(entry["range"].split("-")[0])
    if (first, len(body)) in blocks:
        return cut_block(body, codec, *blocks[first, len(body)])
    lean = bytearray(len(body))
    if whole:
        for (at, length), rows in blocks.items():
            lean[at : at + length] = cut_block(body[at : at + length], codec, *rows)
    for at, length in spans:
        at, end = max(at - first, 0), min(at + length - first, len(body))
        if at < end:
            lean[at:end] = body[at:end]
    return bytes(lean)


def keep(work, name="grid-parts"):
    kept_in = KEPT / name
    kept_in.mkdir(parents=True, exist_ok=True)
    for old in [*kept_in.glob("*.bin"), *kept_in.glob("index.json")]:
        old.unlink()
    points = places_of(work)
    heads = {}
    for entry in answers(work):
        if entry["status"] in (200, 206) and "json" not in (entry["content_type"] or ""):
            heads.setdefault(f"https://{entry['host']}{entry['path']}", []).append(
                (int((entry["range"] or "0-").split("-")[0]), (work / entry["file"]).read_bytes())
            )
    index, packs = [], {}
    for entry in sorted(answers(work), key=lambda e: (e["layer"], e["file"])):
        body = (work / entry["file"]).read_bytes()
        lean = leaner(entry, body, heads, points)
        pack = packs.setdefault(entry["layer"], bytearray())
        kept = []
        for at, piece in pieces(lean):
            kept.append([at, len(pack), len(piece)])
            pack += piece
        told = {k: v for k, v in entry.items() if k not in ("file", "seconds")}
        index.append({**told, "cut": lean != body, "pieces": kept})
    for layer, pack in packs.items():
        (kept_in / f"{layer}.bin").write_bytes(pack)
    lines = ",\n".join(json.dumps(entry) for entry in index)
    (kept_in / "index.json").write_text(f"[\n{lines}\n]\n", encoding="utf-8")


if __name__ == "__main__":
    command, *rest = sys.argv[1:] or [""]
    known = {"serve": (serve, 1), "keep": (keep, 2)}
    if command not in known or not 1 <= len(rest) <= known[command][1]:
        raise SystemExit(__doc__)
    if rest[1:] and not re.fullmatch("[a-z-]+", rest[1]):
        raise SystemExit("the second argument is the name of a folder beside grid-parts")
    known[command][0](pathlib.Path(rest[0]), *rest[1:])

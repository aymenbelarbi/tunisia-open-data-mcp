#!/usr/bin/env python3
"""Compare what `read_grid_values` read with what another reader reads from the same file (#756).

    cargo run --release -p tn-geo-server --example grid_values > ours.txt
    python3 scripts/check-grids.py ours.txt > compared.tsv

For a file, the other reader is GDAL, through rasterio: it opens the publisher's file itself, finds
the cell with the PROJ library, and applies the scale and the mark for no data. For a service that
answers for one point there is no file to read, so its own answer is asked for again and read with
Python; that checks the field and the unit and not the service.

It prints one line for each value, its columns divided by tabs, and ends with exit code 1 when one
differs. The lines of a whole comparison are kept in `fixtures/geo/grid-parts/compared.tsv`, where the
tests find what the other reader read. Needs rasterio. Behind a proxy with its own certificate, set
CURL_CA_BUNDLE for GDAL and SSL_CERT_FILE for Python.
"""

import datetime
import json
import math
import os
import pathlib
import sys
import tomllib
import urllib.request

os.environ.setdefault("GDAL_DISABLE_READDIR_ON_OPEN", "EMPTY_DIR")
AGENT = "geo-research-probe/1.0"
os.environ.setdefault("GDAL_HTTP_USERAGENT", AGENT)
os.environ.setdefault("GDAL_HTTP_MAX_RETRY", "4")
os.environ.setdefault("GDAL_HTTP_RETRY_DELAY", "3")
os.environ.setdefault("CPL_VSIL_CURL_CHUNK_SIZE", "65536")

import rasterio  # noqa: E402
import rasterio.warp  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
TABLE = ROOT / "crates/tn-geo-server/resources/grids.toml"
RECORDED = ROOT / "crates/tn-geo-server/recorded/ras-jebel"
FILES = {}
HELD = []


def measures():
    table = tomllib.loads(TABLE.read_text(encoding="utf-8"))
    return {
        (layer["id"], measure["name"]): (layer, measure)
        for layer in table["layer"]
        for measure in layer["measure"]
    }


def from_file(layer, measure, line):
    """The value of the cell that holds the point, as GDAL has it; None where there is none."""
    address = line["address"]
    if address not in FILES:
        where = f"/vsicurl/{address}"
        if layer["read"] == "recorded":
            where = RECORDED / address.rsplit("/", 1)[1]
        elif layer["read"] == "whole":
            request = urllib.request.Request(address, headers={"User-Agent": AGENT})
            with urllib.request.urlopen(request, timeout=300) as answer:
                HELD.append(rasterio.MemoryFile(answer.read()))
            where = HELD[-1].name
        try:
            FILES[address] = rasterio.open(where)
        except rasterio.errors.RasterioIOError as error:
            if "404" not in str(error) and "does not exist" not in str(error):
                raise
            FILES[address] = None
    grid = FILES[address]
    if grid is None:
        return "no_file"
    [x], [y] = rasterio.warp.transform(
        "EPSG:4326", grid.crs, [line["longitude"]], [line["latitude"]]
    )
    row, column = grid.index(x, y)
    if not (0 <= row < grid.height and 0 <= column < grid.width):
        return "outside"
    band = measure.get("value", 1)
    window = rasterio.windows.Window(column, row, 1, 1)
    value = float(grid.read(band, window=window)[0, 0])
    marks = [grid.nodatavals[band - 1], measure.get("no_data")]
    if math.isnan(value) or any(mark is not None and value == mark for mark in marks):
        return "no_data"
    return value * grid.scales[band - 1] * measure.get("scale", 1.0) + grid.offsets[band - 1]


def from_service(measure, line):
    request = urllib.request.Request(line["address"], headers={"User-Agent": AGENT})
    with urllib.request.urlopen(request, timeout=60) as answer:
        found = json.load(answer)
    for step in measure["pointer"].strip("/").split("/"):
        if isinstance(found, list):
            found = found[int(step)]
        else:
            found = (found or {}).get(step)
    try:
        return float(found)
    except (TypeError, ValueError):
        return "no_data"


def main():
    known = measures()
    different = 0
    gdal = f"rasterio {rasterio.__version__}, GDAL {rasterio.__gdal_version__}"
    print(f"# compared on {datetime.date.today()} with {gdal}")
    print("layer\tmeasure\tperiod\tplace\tours\ttheirs\tsame\taddress")
    for text in pathlib.Path(sys.argv[1]).read_text(encoding="utf-8").splitlines():
        if not text.startswith("{"):
            continue
        line = json.loads(text)
        layer, measure = known[line["layer"], line["measure"]]
        ours = line.get("value", line.get("absent"))
        if layer["read"] == "point":
            theirs = from_service(measure, line)
        else:
            theirs = from_file(layer, measure, line)
        if isinstance(ours, str) or isinstance(theirs, str):
            same = ours == theirs
        else:
            same = math.isclose(ours, theirs, rel_tol=1e-6, abs_tol=1e-9)
        different += not same
        show = [v if isinstance(v, str) else f"{v:.7g}" for v in (ours, theirs)]
        place = line["place"]
        row = [line["layer"], line["measure"], line.get("period", ""), place, *show]
        print("\t".join([*row, "yes" if same else "no", line["address"]]))
        sys.stdout.flush()
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())

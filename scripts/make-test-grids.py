#!/usr/bin/env python3
"""Write the small grids that the tests of tn-geo-grid read, and what GDAL reads from them (#753).

    python3 scripts/make-test-grids.py            # writes fixtures/geo/grids/
    python3 scripts/make-test-grids.py --check    # fails when a file would differ

Each grid has the traits of one that the program reads from a publisher: its compression, its
layout, what a cell's coordinate marks. GDAL writes them and GDAL reads them back, so the reader
under test is compared with another program and not with itself.

Needs rasterio (written with 1.5.2, GDAL 3.12.2). The files are committed, so the tests need
neither. Another version of GDAL may write other bytes for the same values.
"""

import hashlib
import json
import pathlib
import sys
import tempfile

import numpy as np
import rasterio
from rasterio.transform import from_origin

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = ROOT / "fixtures" / "geo" / "grids"
COLUMNS, ROWS = 40, 24
TILES = {"tiled": True, "blockxsize": 16, "blockysize": 16}


def slope(kind, samples=1, seed=0):
    """Numbers that rise to the right and downwards, none of them alike in a row."""
    down, across = np.mgrid[0:ROWS, 0:COLUMNS]
    bands = []
    for band in range(samples):
        values = 100 * (band + 1) + across * 3 + down * 7 + seed
        if np.issubdtype(kind, np.floating):
            values = values + (across * down % 11) / 8 - 90.5
        elif kind == np.uint8:
            values = values % 251
        bands.append(values.astype(kind))
    return np.stack(bands)


def with_gaps(bands, mark):
    """The same, with the mark for no value along one diagonal."""
    for index in range(ROWS):
        bands[:, index, index] = mark
    return bands


def grids():
    """Name, what it stands for, its values, and how GDAL is to write it."""
    degrees = {"crs": "EPSG:4326", "transform": from_origin(9.0, 37.0, 0.05, 0.05)}
    yield "deflate-tiles", with_gaps(slope(np.float32), -9999), {
        **degrees, **TILES, "compress": "deflate", "predictor": 3, "nodata": -9999,
    }
    yield "big-tiles", with_gaps(slope(np.float32), np.nan), {
        **degrees, **TILES, "compress": "deflate", "predictor": 3, "nodata": np.nan, "BIGTIFF": "YES",
    }
    yield "lzw-rows", slope(np.float32), {**degrees, "compress": "lzw", "blockysize": 1}
    yield "lzw-scaled", with_gaps(slope(np.int16), -9999), {
        **degrees, **TILES, "compress": "lzw", "predictor": 2, "nodata": -9999, "BIGTIFF": "YES",
        "scale": 0.1, "ENDIANNESS": "BIG",
    }
    yield "palette", with_gaps(slope(np.uint8) % 10 * 10, 0), {
        **degrees, **TILES, "compress": "deflate", "nodata": 0, "palette": True,
    }
    yield "centres", slope(np.float32, 2), {
        **degrees, **TILES, "compress": "deflate", "predictor": 3, "interleave": "band",
        "point": True,
    }
    yield "four-values", with_gaps(slope(np.uint8, 4), 255), {
        "crs": "EPSG:3857", "transform": from_origin(1_000_000, 4_500_000, 30, 30), **TILES,
        "compress": "deflate", "predictor": 2, "interleave": "pixel", "nodata": 255, "ALPHA": "NO",
    }
    yield "equal-area", with_gaps(slope(np.float64), np.nan), {
        "crs": "EPSG:6933", "transform": from_origin(960_000, 4_320_000, 30, 30), **TILES,
        "compress": "deflate", "predictor": 3, "interleave": "pixel",
    }
    yield "utm", slope(np.uint8), {
        "crs": "EPSG:32632", "transform": from_origin(600_000, 4_100_000, 10, 10), **TILES,
        "compress": "lzw", "nodata": 0,
    }
    yield "plain", slope(np.uint16), {**degrees, "blockysize": ROWS}
    yield "sparse", np.where(np.arange(COLUMNS) < 16, slope(np.int32), 0).astype(np.int32), {
        **degrees, **TILES, "compress": "deflate", "nodata": 0, "SPARSE_OK": "TRUE",
    }
    # Two files that meet at ten degrees east.
    yield "west", slope(np.uint8), {
        "crs": "EPSG:4326", "transform": from_origin(8.0, 37.0, 0.05, 0.05), **TILES,
        "compress": "deflate",
    }
    yield "east", slope(np.uint8, seed=90), {
        "crs": "EPSG:4326", "transform": from_origin(10.0, 37.0, 0.05, 0.05), **TILES,
        "compress": "deflate",
    }
    # Each of these has one trait that the reader refuses.
    yield "refused-packbits", slope(np.uint8), {**degrees, **TILES, "compress": "packbits"}
    yield "refused-carthage", slope(np.uint8), {
        "crs": "EPSG:22332", "transform": from_origin(600_000, 4_100_000, 10, 10), "compress": "lzw",
    }
    yield "refused-rotated", slope(np.uint8), {
        "crs": "EPSG:4326", "transform": rasterio.Affine(0.05, 0.01, 9.0, 0.01, -0.05, 37.0),
    }
    yield "refused-complex", slope(np.complex64), degrees


def write(folder):
    expected, lines = {}, []
    for name, bands, how in grids():
        how = dict(how)
        point, palette, scale = how.pop("point", False), how.pop("palette", False), how.pop("scale", 1)
        path = folder / f"{name}.tif"
        with rasterio.open(
            path, "w", driver="GTiff", width=COLUMNS, height=ROWS, count=len(bands),
            dtype=bands.dtype, **how,
        ) as file:
            file.write(bands)
            if point:
                file.update_tags(AREA_OR_POINT="Point")
            if palette:
                file.write_colormap(1, {code: (code, 0, 255 - code) for code in range(0, 101, 10)})
            if scale != 1:
                file.scales = (scale,)
        if not name.startswith("refused"):
            with rasterio.open(path) as file:
                read = file.read(masked=True).astype("float64") * scale
                # A file without a mark still marks "not a number" by being one.
                gone = np.ma.getmaskarray(read) | np.isnan(read.data)
                expected[name] = [
                    [None if lost else value for value, lost in zip(row, lacks)]
                    for band, holes in zip(read.data.tolist(), gone.tolist())
                    for row, lacks in zip(band, holes)
                ]
        lines.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")
    (folder / "expected.json").write_text(
        "{\n" + ",\n".join(
            f"{json.dumps(name)}: [\n" + ",\n".join(json.dumps(row) for row in rows) + "\n]"
            for name, rows in expected.items()
        ) + "\n}\n"
    )
    (folder / "SHA256SUMS").write_text("\n".join(lines) + "\n")


def main():
    if "--check" not in sys.argv[1:]:
        TARGET.mkdir(parents=True, exist_ok=True)
        write(TARGET)
        return 0
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        write(folder)
        differ = [
            path.name for path in sorted(folder.iterdir())
            if not (TARGET / path.name).is_file()
            or (TARGET / path.name).read_bytes() != path.read_bytes()
        ]
    for name in differ:
        print(f"make-test-grids: {name} would differ", file=sys.stderr)
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())

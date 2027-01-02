#!/usr/bin/env python3
"""Writes crates/tn-geo-server/recorded/shoreline-change.tsv from the coast file of Digital Earth
Africa (#776).

    curl -O https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/v0.4.4/deafricacoastlines_v0.4.4.gpkg
    python3 -I scripts/record-shoreline.py deafricacoastlines_v0.4.4.gpkg

The file is a GeoPackage of 2.3 GB for the coast of Africa, too large to ask for one question.
Of it this program takes the publisher's own summary, one point for each kilometre of coast, where
it lies in Tunisia. Nothing is worked out: each number is the publisher's. The summary names no
country, so a point belongs to the country that the nearest of the publisher's measured points
names, which are 30 m apart along the coast.

A GeoPackage is an SQLite database, which Python reads without a further package. The file is
local: this program makes no request. It writes only when the file is the one named in EXPECTED,
and the same file gives the same bytes. For a new edition, change EXPECTED in the same commit as
the table (docs/06-runbooks/geo-data.md).
"""

import hashlib
import math
import pathlib
import sqlite3
import struct
import sys

VERSION = "v0.4.4"
ADDRESS = (
    "https://deafrica-services.s3.af-south-1.amazonaws.com/coastlines/"
    f"{VERSION}/deafricacoastlines_{VERSION}.gpkg"
)
EXPECTED = {
    "sha256": "2d2b01035ed7dbbf5b331e4bd2424b8019b6fb6a2f987b268fbc116b9da26695",
    "rows": 3782,
    "without_rate": 178,
}
TABLE = (
    pathlib.Path(__file__).resolve().parent.parent
    / "crates/tn-geo-server/recorded/shoreline-change.tsv"
)
SUMMARY = "hotspots_zoom_3"
MEASURED = "rates_of_change"

# A box around the coast of Tunisia in the metres of the file, EPSG:6933: 7.3 to 12 degrees east,
# and from the Libyan border to beyond Galite.
WEST, EAST, SOUTH, NORTH = 704_000.0, 1_158_000.0, 3_900_000.0, 4_490_000.0

HEADER = """\
# How fast the coast moves: a point for each kilometre of the coast of Tunisia, with the rate of
# 2000 to 2025 in metres a year. The publisher's file is 2.3 GB, too large to read for a question.
# Made by `python3 -I scripts/record-shoreline.py`, not by hand.
#
# title        Digital Earth Africa Coastlines {version}: coastal change hotspots, 1 km
# publisher    Digital Earth Africa
# address      {address}
# edition      version 0.4.4; yearly shorelines of 2000 to 2025
# retrieved    {retrieved}
# terms        Creative Commons Attribution 4.0
# sha256       {sha256}
# steps        the layer {summary}, and of it the points whose nearest point of the layer
#              {measured} is in Tunisia; positions from EPSG:6933 to degrees on WGS 84; five
#              columns kept of 35; no number changed
#
"""

# ---------------------------------------------------------------- from EPSG:6933 to degrees

A = 6_378_137.0
F = 1 / 298.257223563
E2 = F * (2 - F)
E = math.sqrt(E2)
K0 = math.cos(math.radians(30)) / math.sqrt(1 - E2 * math.sin(math.radians(30)) ** 2)


def authalic(sine):
    """Twice the area between the equator and a latitude, over the square of the axis."""
    return (1 - E2) * (
        sine / (1 - E2 * sine * sine) - math.log((1 - E * sine) / (1 + E * sine)) / (2 * E)
    )


def degrees(east, north):
    """Latitude and longitude of a point of the cylindrical equal-area grid, EPSG:6933."""
    wanted = 2 * K0 * north / A
    low, high = -1.0, 1.0
    for _ in range(60):
        middle = (low + high) / 2
        if authalic(middle) < wanted:
            low = middle
        else:
            high = middle
    return math.degrees(math.asin(low)), math.degrees(east / (A * K0))


# -------------------------------------------------------------------------- the GeoPackage


def point(blob):
    """The two coordinates of a point as a GeoPackage stores it."""
    envelope = {0: 0, 1: 32, 2: 48, 3: 48, 4: 64}[(blob[3] >> 1) & 7]
    at = 8 + envelope
    order = "<" if blob[at] == 1 else ">"
    kind, east, north = struct.unpack_from(order + "Idd", blob, at + 1)
    if kind != 1:
        raise SystemExit(f"a geometry of kind {kind} where a point was expected")
    return east, north


def inside(database, layer, columns):
    """The rows of a layer whose point is in the box."""
    return database.execute(
        f'SELECT f.geom, {columns} FROM "{layer}" f JOIN "rtree_{layer}_geom" r ON r.id = f.fid '
        "WHERE r.minx > ? AND r.maxx < ? AND r.miny > ? AND r.maxy < ? ORDER BY f.fid",
        (WEST, EAST, SOUTH, NORTH),
    )


def countries(database):
    """The measured points, by squares of two kilometres."""
    squares = {}
    for blob, country in inside(database, MEASURED, "f.country"):
        east, north = point(blob)
        squares.setdefault((int(east // 2000), int(north // 2000)), []).append(
            (east, north, country)
        )
    return squares


def nearest_country(squares, east, north):
    column, row = int(east // 2000), int(north // 2000)
    near = [
        (math.hypot(e - east, n - north), country or "")
        for i in (-1, 0, 1)
        for j in (-1, 0, 1)
        for e, n, country in squares.get((column + i, row + j), [])
    ]
    return min(near)[1] if near else ""


def checksum(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        while block := file.read(1 << 20):
            digest.update(block)
    return digest.hexdigest()


def number(value):
    return "" if value is None else f"{value:g}"


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    path = pathlib.Path(sys.argv[1]).resolve()
    found = checksum(path)
    database = sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)
    squares = countries(database)
    rows, without = [], 0
    for blob, rate, p_value, error, points, certainty in inside(
        database, SUMMARY, "f.rate_time, f.sig_time, f.se_time, f.n, f.certainty"
    ):
        east, north = point(blob)
        if nearest_country(squares, east, north) != "Tunisia":
            continue
        without += rate is None
        latitude, longitude = degrees(east, north)
        rows.append(
            (
                f"{latitude:.5f}",
                f"{longitude:.5f}",
                number(rate),
                number(p_value),
                number(error),
                str(points),
                certainty,
            )
        )
    result = {"sha256": found, "rows": len(rows), "without_rate": without}
    if result != EXPECTED:
        raise SystemExit(f"not the file or not the rows expected: {result}")
    # North to south along the coast is not an order the file has; its own order is kept.
    lines = ["latitude\tlongitude\trate_time\tsig_time\tse_time\tn\tcertainty"]
    lines += ["\t".join(row) for row in rows]
    header = HEADER.format(
        version=VERSION,
        address=ADDRESS,
        retrieved="2027-01-02",
        sha256=found,
        summary=SUMMARY,
        measured=MEASURED,
    )
    TABLE.write_text(header + "\n".join(lines) + "\n", encoding="utf-8")
    print(f"{TABLE.name}: {len(rows)} rows, {TABLE.stat().st_size} bytes")


if __name__ == "__main__":
    main()

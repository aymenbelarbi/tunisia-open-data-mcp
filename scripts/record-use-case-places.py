#!/usr/bin/env python3
"""Record the places that the use cases of `get_geographic_evidence` read (#776).

    python3 scripts/record-use-case-places.py

Asks each map service the question that `crates/tn-geo-server/resources/features.toml` holds for
it, and keeps the records around the place of the use case in `fixtures/geo/use-case-parts/`:
those in a square a quarter wider than the distance asked for, so that some are too far away.
Positions keep six decimals, which is 0.1 m. Gone are the records that the program withholds and
the address that the earthquake service repeats, and a total that a service states is that of the
records kept.

The grids of the same use cases are recorded by `scripts/record-grid-parts.py`.
"""

import hashlib
import json
import math
import os
import pathlib
import tomllib
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
GEO = ROOT / "fixtures/geo"
# The layers that the plan of each use case names, other than files and recorded tables.
LAYERS = {
    "exploration": [
        "hydrocarbon-permits",
        "hydrocarbon-concessions",
        "hydrocarbon-open-blocks",
        "crustal-faults",
        "earthquakes",
    ],
    "city-zone": ["sousse-zoning-2008"],
}
KM_IN_A_DEGREE = 111.2
WIDER = 1.25


def corners(geometry):
    """Every position of a shape, longitude first."""
    if not geometry:
        return
    if geometry["type"] == "GeometryCollection":
        for part in geometry["geometries"]:
            yield from corners(part)
        return
    waiting = [geometry["coordinates"]]
    while waiting:
        item = waiting.pop()
        if item and isinstance(item[0], (int, float)):
            yield item[0], item[1]
        else:
            waiting.extend(item)


def rounded(value):
    """The same value, with six decimals at most in every position."""
    if isinstance(value, list):
        return [rounded(item) for item in value]
    if isinstance(value, dict):
        return {key: rounded(item) for key, item in value.items()}
    return round(value, 6) if isinstance(value, float) else value


def is_near(feature, asked):
    reach = asked["within_km"] * WIDER / KM_IN_A_DEGREE
    reach_east = reach / math.cos(math.radians(asked["latitude"]))
    places = list(corners(feature.get("geometry")))
    if not places:
        return False
    east, north = zip(*places)
    return (
        min(north) <= asked["latitude"] + reach
        and max(north) >= asked["latitude"] - reach
        and min(east) <= asked["longitude"] + reach_east
        and max(east) >= asked["longitude"] - reach_east
    )


def is_withheld(feature, layer):
    for rule in layer.get("withheld", []):
        value = str(feature["properties"].get(rule["from"]) or "").strip().lower()
        if any(value.startswith(start) for start in rule["begins"]):
            return True
    return False


def main():
    table = tomllib.loads(
        (ROOT / "crates/tn-geo-server/resources/features.toml").read_text(encoding="utf-8")
    )
    layers = {layer["id"]: layer for layer in table["layer"]}
    cases = {case["case"]: case["arguments"] for case in json.loads((GEO / "use-cases.json").read_bytes())}
    agent = os.environ.get("TN_USER_AGENT", "tn-geo-recorder/1.0")
    for case, names in LAYERS.items():
        for name in names:
            for part, url in enumerate(layers[name]["service"]["urls"], 1):
                request = urllib.request.Request(url, headers={"User-Agent": agent})
                with urllib.request.urlopen(request, timeout=60) as answer:
                    body = answer.read()
                found = json.loads(body)
                whole = len(found["features"])
                found["features"] = [
                    feature
                    for feature in found["features"]
                    if is_near(feature, cases[case]) and not is_withheld(feature, layers[name])
                ]
                for feature in found["features"]:
                    feature["geometry"] = rounded(feature["geometry"])
                found.get("metadata", {}).pop("url", None)
                for total in ("count", "totalFeatures", "numberMatched", "numberReturned"):
                    for holder in (found, found.get("metadata", {})):
                        if isinstance(holder.get(total), int):
                            holder[total] = len(found["features"])
                found.pop("bbox", None)
                file = GEO / "use-case-parts" / f"{name}-{part}.json"
                file.write_text(
                    json.dumps(found, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8"
                )
                print(
                    f"| `{file.name}` | {len(found['features'])} of {whole} records "
                    f"| `{hashlib.sha256(body).hexdigest()}` | [{urllib.parse.urlsplit(url).netloc}]({url}) |"
                )


if __name__ == "__main__":
    main()

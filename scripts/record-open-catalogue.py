#!/usr/bin/env python3
"""Record the list of a catalogue that is read by its open pages (ADR-0040).

The culture catalogue closes `/api/` in its robots file. Its open pages name every dataset and
file and leave out three things the tools need: a dataset's slug, its themes, and which files
are loaded as tables. This script reads the pages that do say those, and writes
`crates/tn-ckan-client/recorded/openculture.json`, which the program is published with.

Every page is asked for once, ten seconds apart, which is the `Crawl-Delay` of that robots
file. A full reading takes about two and a half hours, nearly all of it the question "is this
file a table?", asked once per spreadsheet. The pages are kept in a folder, so an interrupted
reading goes on where it stopped, and `--from` builds the list again without the network.

    python3 scripts/record-open-catalogue.py WORK_FOLDER
    python3 scripts/record-open-catalogue.py --from WORK_FOLDER

Not recorded: the contact of a dataset (people's names and mail addresses), a row of any
table, and mail addresses and telephone numbers inside a description.
"""

import argparse
import calendar
import html
import json
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

BASE = "http://www.openculture.gov.tn"
AGENT = "geo-research-probe/1.0"
PAUSE = 10
OUT = Path(__file__).resolve().parent.parent / "crates/tn-ckan-client/recorded/openculture.json"
DCT, DCAT = "http://purl.org/dc/terms/", "http://www.w3.org/ns/dcat#"
TABULAR = {"CSV", "XLS", "XLSX", "GEOJSON", ""}
# Named by the portal's own status page on 2026-12-11, its last reading before this list.
EXTENSIONS = ["datastore", "xloader", "dcat", "dcat_json_interface", "spatial_metadata",
              "spatial_query", "harvest", "ckan_harvester"]
PRIVATE = [re.compile(r"[\w.+-]+@[\w-]+\.[\w.-]+"),
           re.compile(r"(?<![\d.])(?:\+?216[ .-]?)?\d{2}[ .]\d{3}[ .]\d{3}(?![\d.])")]


class Pages:
    """The pages of one reading, each fetched once and kept in a folder."""

    def __init__(self, folder, offline):
        self.folder, self.offline, self.last = Path(folder), offline, 0.0

    def get(self, name, path):
        """The text of a page, or None for one that is not there."""
        kept, absent = self.folder / name, self.folder / f"{name}.absent"
        if kept.exists():
            return kept.read_text(encoding="utf-8")
        if absent.exists():
            return None
        if self.offline:
            sys.exit(f"{kept} is missing: run without --from to read it")
        time.sleep(max(0.0, self.last + PAUSE - time.time()))
        self.last = time.time()
        request = urllib.request.Request(BASE + path, headers={"User-Agent": AGENT})
        try:
            with urllib.request.urlopen(request, timeout=90) as answer:
                text = answer.read().decode("utf-8")
        except urllib.error.HTTPError as refusal:
            if refusal.code != 404:
                raise
            absent.touch()
            return None
        kept.write_text(text, encoding="utf-8")
        print(f"{name}: {len(text):,} characters", file=sys.stderr)
        return text


def first(node, key):
    for value in node.get(key, []):
        return value.get("@value", value.get("@id"))
    return None


def segment(address):
    return address.rstrip("/").rsplit("/", 1)[-1]


def clean(text):
    """A description without mail addresses and telephone numbers."""
    for pattern in PRIVATE:
        text = pattern.sub("", text)
    return text.replace("\r\n", "\n").strip()


def listed(page, kind):
    """`slug -> title` from the page of themes or of publishers."""
    found = re.findall(rf'<h2 class="media-heading">(.*?)</h2>.*?href="/{kind}/([^"/]+)"', page, re.S)
    return {slug: html.unescape(title).strip() for title, slug in found}


def feed(pages, name, path):
    """Every entry of a feed, across its pages of twenty: `uuid -> slug`."""
    found, number = {}, 1
    while True:
        text = pages.get(f"{name}-{number}.atom", f"{path}?page={number}") or ""
        entries = re.findall(r"<entry>.*?</entry>", text, re.S)
        for entry in entries:
            uuid = re.search(r"<id>[^<]*/dataset/([0-9a-f-]{36})</id>", entry).group(1)
            names = re.findall(r'package_show\?id=([^"&]+)"', entry)
            found[uuid] = next((n for n in names if n != uuid), uuid)
        if len(entries) < 20:
            return found
        number += 1


def build(pages):
    graph, number, total = [], 1, None
    while total is None or sum(f"{DCAT}Dataset" in n["@type"] for n in graph) < total:
        page = json.loads(pages.get(f"list{number}.jsonld", f"/catalog.jsonld?page={number}"))
        graph += page
        total = next(int(n["http://www.w3.org/ns/hydra/core#totalItems"][0]["@value"])
                     for n in page if "http://www.w3.org/ns/hydra/core#totalItems" in n)
        number += 1
    nodes = {node["@id"]: node for node in graph}
    themes = listed(pages.get("themes.html", "/group/"), "group")
    bodies = listed(pages.get("publishers.html", "/organization/"), "organization")
    slug_of = {title: slug for slug, title in bodies.items()}
    filed = {theme: feed(pages, f"g-{theme}", f"/feeds/group/{theme}.atom") for theme in themes}
    slugs = feed(pages, "all", "/feeds/dataset.atom")
    for members in filed.values():
        slugs.update(members)

    publishers, datasets = {}, []
    for node in graph:
        if f"{DCAT}Dataset" not in node["@type"]:
            continue
        uuid = first(node, f"{DCT}identifier")
        address = first(node, f"{DCT}publisher")
        title = (first(nodes[address], "http://xmlns.com/foaf/0.1/name") or "").strip()
        body = {"id": segment(address), "name": slug_of.get(title, segment(address)), "title": title}
        publishers[body["name"]] = body
        files = []
        for reference in node.get(f"{DCAT}distribution", []):
            file = nodes[reference["@id"]]
            ident, form = segment(file["@id"]), first(file, f"{DCT}format")
            table = (form or "").upper() in TABULAR and \
                pages.get(f"table-{ident}.json", f"/datastore/dump/{ident}?format=json&limit=1") is not None
            files.append(dropped({
                "id": ident, "package_id": uuid, "name": first(file, f"{DCT}title"),
                "description": clean(first(file, f"{DCT}description") or ""), "format": form,
                "url": first(file, f"{DCAT}accessURL"), "mimetype": first(file, f"{DCAT}mediaType"),
                "created": first(file, f"{DCT}issued"), "last_modified": first(file, f"{DCT}modified"),
                "datastore_active": table}))
        datasets.append(dropped({
            "id": uuid, "name": slugs.get(uuid, uuid), "title": first(node, f"{DCT}title"),
            "title_ar": first(node, f"{DCT}title_ar"),
            "notes": clean(first(node, f"{DCT}description") or ""),
            "notes_ar": clean(first(node, f"{DCT}description_ar") or ""),
            "metadata_created": first(node, f"{DCT}issued"), "metadata_modified": first(node, f"{DCT}modified"),
            "license_url": first(node, f"{DCT}license"), "num_resources": len(files), "organization": body,
            "groups": [{"name": t, "title": themes[t]} for t in sorted(themes) if uuid in filed[t]],
            "tags": [{"name": tag["@value"]} for tag in node.get(f"{DCAT}keyword", [])],
            "resources": files}))
    for slug, title in bodies.items():
        publishers.setdefault(slug, {"id": "", "name": slug, "title": title})
    day = min((pages.folder / f"list{n}.jsonld").stat().st_mtime for n in range(1, number))
    moment = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(day))
    return {
        "_comment": "Written by scripts/record-open-catalogue.py from the pages that the robots "
                    "file of this catalogue leaves open. No contact, no row of a table.",
        "portal": segment(BASE), "recorded": moment, "recorded_at": calendar.timegm(time.gmtime(day)),
        "extensions": EXTENSIONS,
        "themes": [{"name": slug, "title": themes[slug]} for slug in sorted(themes)],
        "publishers": [publishers[slug] for slug in sorted(publishers)],
        "datasets": datasets}


def dropped(record):
    """A record without the fields that are empty, as the program reads an absent one."""
    return {key: value for key, value in record.items() if value not in (None, "", [], False)}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("folder", help="where the pages are kept")
    parser.add_argument("--from", dest="offline", action="store_true", help="build from kept pages only")
    given = parser.parse_args()
    Path(given.folder).mkdir(parents=True, exist_ok=True)
    found = build(Pages(given.folder, given.offline))
    lines = [json.dumps(dataset, ensure_ascii=False, separators=(",", ":")) for dataset in found.pop("datasets")]
    head = json.dumps(found, ensure_ascii=False, indent=1)[:-2]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(f'{head},\n "datasets": [\n' + ",\n".join(lines) + "\n]}\n", encoding="utf-8")
    tables = sum(line.count('"datastore_active":true') for line in lines)
    files = sum(line.count('"package_id"') for line in lines)
    print(f"{OUT}: {len(lines)} datasets, {files} files, {tables} of them tables")


if __name__ == "__main__":
    main()

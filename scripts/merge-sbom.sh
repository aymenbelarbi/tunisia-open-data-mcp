#!/usr/bin/env bash
# Merge the per-crate CycloneDX documents into one that covers the whole archive.
#
# # Why this exists
#
# `cargo cyclonedx` emits one bill of materials per workspace member — twenty of
# them here. Every release archive holds **all eight** server binaries. The
# release workflow attested one of those twenty against every archive, so the
# document said `tn-opendata-mcp` and the tarball beside it also contained
# `tn-environnement-mcp` and `tn-interieur-mcp`.
#
# Measured on 2026-08-16, at v0.4.0's dependency set:
#
#   attested (tn-opendata-mcp)      258 components
#   union across all eight binaries 289 components
#   shipped but unlisted             31 components
#
# Those thirty-one are the HTML-scraping stack the two crawler binaries pull in
# — `scraper`, `html5ever`, `cssparser`, `ego-tree` and their dependencies. A
# vulnerability scanner reading the release's SBOM would report the archive
# clean of a CVE whose affected code is inside it. An SBOM that is *quietly
# partial* is worse than none, for the same reason a guessable token is worse
# than an obvious hole: it looks solved.
#
# # What is merged, and what is deliberately kept
#
# Components are unioned and deduplicated by `bom-ref`, falling back to `purl`
# then `name@version` — three keys because a CycloneDX document is not obliged
# to carry all of them, and collapsing two distinct crates into one would
# under-report exactly like the defect above.
#
# The `metadata.component` of the merged document describes the **workspace**,
# not any one crate. Naming a crate there would reintroduce the confusion in a
# subtler place: a reader who trusts that field would again believe the archive
# holds one program.
#
# Every member is included, including `tn-conformance`, which is `publish =
# false` and never ships. That over-declares by a handful of dev-only crates and
# it is the right direction: a superset tells a scanner about something that is
# not there, a subset stays silent about something that is.
#
# Usage: merge-sbom.sh <input-dir> <output-file>

set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <directory of *.cdx.json> <output file>" >&2
  exit 2
fi

in_dir=$1
out_file=$2

if [ ! -d "$in_dir" ]; then
  echo "error: $in_dir is not a directory" >&2
  exit 1
fi

shopt -s nullglob
inputs=("$in_dir"/*.cdx.json)
shopt -u nullglob

if [ "${#inputs[@]}" -eq 0 ]; then
  # Failing here rather than writing an empty document: a zero-component SBOM
  # attested against a real archive is the most confident possible lie.
  echo "error: no *.cdx.json under $in_dir — did cargo cyclonedx run?" >&2
  exit 1
fi

python3 - "$out_file" "${inputs[@]}" <<'PY'
import json
import sys

out_path, *sources = sys.argv[1:]

merged = {}
spec_version = None
serial_source = None

for path in sorted(sources):
    with open(path, encoding="utf-8") as handle:
        document = json.load(handle)

    # Every input comes from one `cargo cyclonedx` invocation, so a disagreeing
    # specVersion means the inputs were not produced together and the merge
    # would silently mix schemas.
    version = document.get("specVersion")
    if spec_version is None:
        spec_version, serial_source = version, path
    elif version != spec_version:
        sys.exit(
            f"error: {path} is CycloneDX {version} but {serial_source} is "
            f"{spec_version}; the inputs were not generated together"
        )

    for component in document.get("components", []):
        key = (
            component.get("bom-ref")
            or component.get("purl")
            or f"{component.get('name')}@{component.get('version')}"
        )
        merged.setdefault(key, component)

bom = {
    "bomFormat": "CycloneDX",
    "specVersion": spec_version,
    "version": 1,
    "metadata": {
        # The workspace, not a crate. See the header.
        "component": {
            "type": "application",
            "name": "tunisia-open-data-mcp",
            "description": (
                "Every binary in the release archives, and every dependency of "
                "all of them."
            ),
        }
    },
    "components": [merged[key] for key in sorted(merged)],
}

with open(out_path, "w", encoding="utf-8") as handle:
    json.dump(bom, handle, indent=2, sort_keys=True)
    handle.write("\n")

print(f"{out_path}: {len(merged)} components from {len(sources)} documents")
PY

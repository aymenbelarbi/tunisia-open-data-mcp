#!/usr/bin/env python3
"""Write the MCP Registry server.json of one program, and validate it offline.

    scripts/make-server-json.py <program> <version> <bundle-dir> <out-file>
    scripts/make-server-json.py --check <file>

The text (title, description, repository, website) comes from the bundle manifest
scripts/mcpb/<program>.json, the same file that makes the bundle, so the two cannot drift.
The packages are the bundles found in <bundle-dir> for this program and version: one entry
per `<program>-<version>-<platform>-<arch>.mcpb`, with the SHA-256 read from the `.sha256`
file the packaging step wrote beside it and the download address on the GitHub release page
of the tag v<version>.

The result is checked against scripts/registry/server.schema.json (the registry's schema, kept
in the repository; its source and date are in server.schema.SOURCE.txt). The check uses the
`jsonschema` module when it is installed. When it is not, a structural check of the fields the
schema requires runs instead, and the line printed says which one ran: it never claims the
full schema check when it did not run it.

Exit status: 0 written and valid, 2 a refusal with the reason on stderr.
"""
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCHEMA_PATH = os.path.join(ROOT, "scripts", "registry", "server.schema.json")
# The registry namespace. io.github.<owner>/ is the one the registry verifies by the owner's
# GitHub sign-in. The repository owner confirms it before anything is published
# (docs/04-ops-reference/RELEASE.md, "The MCP Registry").
NAMESPACE = "io.github.aymenbelarbi"


def die(message):
    sys.stderr.write(f"make-server-json: {message}\n")
    sys.exit(2)


def structural_check(document, schema):
    """The required fields, patterns and lengths of the schema, for ServerDetail and Package."""
    defs = schema["definitions"]
    problems = []

    def check_object(value, definition, where):
        if not isinstance(value, dict):
            problems.append(f"{where}: not an object")
            return
        for field in definition.get("required", []):
            if field not in value:
                problems.append(f"{where}: required field '{field}' is missing")
        for field, rule in definition.get("properties", {}).items():
            if field not in value:
                continue
            item = value[field]
            if "$ref" in rule and rule["$ref"].endswith("/Repository"):
                check_object(item, defs["Repository"], f"{where}.{field}")
            if rule.get("type") == "string":
                if not isinstance(item, str):
                    problems.append(f"{where}.{field}: not a string")
                    continue
                if len(item) < rule.get("minLength", 0) or len(item) > rule.get("maxLength", 10**9):
                    problems.append(f"{where}.{field}: length {len(item)} is outside the schema's limits")
                if "pattern" in rule and not re.search(rule["pattern"], item):
                    problems.append(f"{where}.{field}: does not match {rule['pattern']}")

    check_object(document, defs["ServerDetail"], "server.json")
    for index, package in enumerate(document.get("packages", [])):
        check_object(package, defs["Package"], f"packages[{index}]")
        transport = package.get("transport")
        if isinstance(transport, dict) and transport.get("type") != "stdio":
            problems.append(f"packages[{index}].transport.type must be stdio for a program started by the assistant")
    return problems


def validate(document):
    """Returns (how, problems). how says which check ran."""
    with open(SCHEMA_PATH, encoding="utf-8") as handle:
        schema = json.load(handle)
    try:
        import jsonschema
    except ImportError:
        return "structural check only (the jsonschema module is not installed)", structural_check(document, schema)
    validator = jsonschema.Draft7Validator(schema, format_checker=jsonschema.FormatChecker())
    problems = [
        f"{'/'.join(str(p) for p in error.absolute_path) or 'server.json'}: {error.message}"
        for error in validator.iter_errors(document)
    ]
    problems += structural_check(document, schema)
    return "the registry's JSON schema, offline (jsonschema)", sorted(set(problems))


def build(program, version, bundle_dir):
    manifest_path = os.path.join(ROOT, "scripts", "mcpb", f"{program}.json")
    if not os.path.isfile(manifest_path):
        die(f"no bundle manifest for {program} ({manifest_path})")
    with open(manifest_path, encoding="utf-8") as handle:
        manifest = json.load(handle)
    with open(SCHEMA_PATH, encoding="utf-8") as handle:
        schema_id = json.load(handle)["$id"]
    repository = manifest["repository"]["url"]
    packages = []
    prefix = f"{program}-{version}-"
    for name in sorted(os.listdir(bundle_dir)):
        if not (name.startswith(prefix) and name.endswith(".mcpb")):
            continue
        sums = os.path.join(bundle_dir, name + ".sha256")
        if not os.path.isfile(sums):
            die(f"{name} has no {name}.sha256 beside it")
        digest = open(sums, encoding="utf-8").read().split()[0]
        packages.append({
            "registryType": "mcpb",
            "identifier": f"{repository}/releases/download/v{version}/{name}",
            "fileSha256": digest,
            "transport": {"type": "stdio"},
        })
    if not packages:
        die(f"no bundle of {program} {version} in {bundle_dir}")
    return {
        "$schema": schema_id,
        "name": f"{NAMESPACE}/{program}",
        "title": manifest["display_name"],
        "description": manifest["description"],
        "version": version,
        "websiteUrl": repository,
        "repository": {"url": repository, "source": "github"},
        "packages": packages,
    }


def main(argv):
    if len(argv) == 3 and argv[1] == "--check":
        document = json.load(open(argv[2], encoding="utf-8"))
        how, problems = validate(document)
        if problems:
            die(f"{argv[2]} is refused by {how}:\n  " + "\n  ".join(problems))
        print(f"make-server-json: {argv[2]} is valid ({how})")
        return
    if len(argv) != 5:
        die("usage: make-server-json.py <program> <version> <bundle-dir> <out-file> | --check <file>")
    program, version, bundle_dir, out = argv[1:5]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?", version):
        die(f"{version} is not a version such as 1.0.0")
    document = build(program, version, bundle_dir)
    how, problems = validate(document)
    if problems:
        die(f"the server.json for {program} is refused by {how}:\n  " + "\n  ".join(problems))
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "w", encoding="utf-8") as handle:
        json.dump(document, handle, indent=2, ensure_ascii=False)
        handle.write("\n")
    print(f"make-server-json: wrote {out} ({len(document['packages'])} package(s); validated by {how})")


main(sys.argv)

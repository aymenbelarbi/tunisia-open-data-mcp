#!/usr/bin/env python3
"""Reduce the captured tool replies to what the film shows. Nothing is added: every value is copied from a reply."""
import json, sys
src, dst = sys.argv[1], sys.argv[2]
L = lambda f: json.load(open(f"{src}/{f}"))
mus = L("demo_museums.json"); meta = L("demo_olive_metadata.json"); rows = L("demo_olive_rows.json")
srch = json.load(open(f"{src}/search_olive.json")); lp = json.load(open(f"{src}/list_portals.json"))
ms = mus["reply"]["result"]["structuredContent"]; md = meta["reply"]["result"]["structuredContent"]; rs = rows["reply"]["result"]["structuredContent"]
ss = srch["result"]["structuredContent"]
out = {
 "server": "tn-opendata-mcp", "server_version": "1.0.0",
 "museums": {
   "tool": mus["tool"], "arguments": mus["arguments"], "called_at_utc": mus["called_at_utc"],
   "matched": ms["data"]["matched"], "portal": ms["data"]["portal"], "source_url": ms["source"]["url"], "retrieved_at": ms["source"]["retrieved_at"],
   "caveats": [c["caveat"] for c in ms["caveats"]],
   "places": [{"name": p["name"], "lat": p["latitude"], "lon": p["longitude"], "dataset": p["source_dataset"]} for p in ms["data"]["places"]]},
 "search": {"tool": "search_tunisian_open_data", "arguments": {"query": "huile d'olive", "limit": 5}, "total_matched": ss["data"]["total_matched"], "portal": ss["data"]["portal"],
            "first": {k: ss["data"]["datasets"][0][k] for k in ("name", "title", "organization", "formats")}},
 "metadata": {"tool": meta["tool"], "arguments": meta["arguments"], "title": md["data"]["title"], "organization": md["data"]["organization"],
              "licence": md["source"]["terms"]["licence"], "last_modified": md["data"].get("last_modified")},
 "table": {"tool": rows["tool"], "arguments": rows["arguments"], "called_at_utc": rows["called_at_utc"], "retrieved_at": rs["source"]["retrieved_at"],
           "portal": rs["source"]["portal"], "columns": rs["data"]["columns"], "rows": rs["data"]["rows"], "total_rows_parsed": rs["data"].get("total_rows_parsed")},
 "portals_seen_live": [{"id": p["id"], "dataset_count": p.get("dataset_count"), "measured": p.get("dataset_count_measured"), "reachability": p.get("reachability")} for p in lp["result"]["structuredContent"]["data"]],
}
json.dump(out, open(f"{dst}/demo.json", "w"), ensure_ascii=False, indent=1)
json.dump({"arguments": rows["arguments"], "result": rows["reply"]["result"]}, open(f"{dst}/widget-result.json", "w"), ensure_ascii=False)
print("places", len(out["museums"]["places"]), "rows", len(out["table"]["rows"]), "of", out["table"]["total_rows_parsed"], "| search total", out["search"]["total_matched"], "| first", out["search"]["first"]["name"])
print("portals live:", [(p["id"], p["dataset_count"], p["reachability"]) for p in out["portals_seen_live"]])
print("museum caveats", out["museums"]["caveats"], "| table rows:", [r for r in out["table"]["rows"]][-6:])

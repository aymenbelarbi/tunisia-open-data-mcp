#!/usr/bin/env python3
"""Capture the real tool calls the film shows, from the 1.0.0 build of tn-opendata-mcp."""
import json, subprocess, sys, os, select, time
out = sys.argv[2]
p = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1,
                     env={**os.environ, "TN_MCP_PING_INTERVAL_SECS": "0"})  # rpc() takes any line with its id for the answer
n = [0]
def rpc(method, params=None, timeout=120):
    n[0] += 1; i = n[0]
    p.stdin.write(json.dumps({"jsonrpc":"2.0","id":i,"method":method,"params":params or {}}) + "\n"); p.stdin.flush()
    end = time.time() + timeout
    while time.time() < end:
        r, _, _ = select.select([p.stdout], [], [], 1.0)
        if not r: continue
        line = p.stdout.readline()
        if not line: break
        try: o = json.loads(line)
        except Exception: continue
        if o.get('id') == i: return o
    return None
def call(name, args, save):
    t0 = time.time(); o = rpc("tools/call", {"name": name, "arguments": args})
    rec = {"tool": name, "arguments": args, "seconds": round(time.time() - t0, 2), "called_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t0)), "reply": o}
    json.dump(rec, open(os.path.join(out, save), 'w'), ensure_ascii=False, indent=1)
    return (o or {}).get('result', {}).get('structuredContent') or {}
rpc("initialize", {"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"launch-film-capture","version":"1"}})
p.stdin.write(json.dumps({"jsonrpc":"2.0","method":"notifications/initialized"}) + "\n"); p.stdin.flush()
tools = {t['name']: t for t in rpc("tools/list")['result']['tools']}
def raw(name, args, save):
    o = rpc("tools/call", {"name": name, "arguments": args})
    json.dump(o, open(os.path.join(out, save), 'w'), ensure_ascii=False, indent=1)
raw("list_portals", {}, "list_portals.json")
raw("search_tunisian_open_data", {"query": "huile d'olive", "limit": 5}, "search_olive.json")
m = call("find_cultural_sites", {"query": "musee", "limit": 200}, "demo_museums.json")
d = m.get('data', {}); pl = d.get('places', [])
print('museums matched', d.get('matched'), 'returned', len(pl), 'validated', d.get('map_validated_at'))
lat = [x['latitude'] for x in pl]; lon = [x['longitude'] for x in pl]
print('lat range', min(lat), max(lat), 'lon range', min(lon), max(lon))
import collections
print('by dataset', collections.Counter(x['source_dataset'] for x in pl))
for x in pl[:200]:
    if all(ord(c) < 0x250 for c in x['name']): print('   ', x['name'], round(x['latitude'], 3), round(x['longitude'], 3), x['source_dataset'][:40])
gm = tools['get_dataset_metadata']['inputSchema']; print('get_dataset_metadata props', list(gm['properties'].keys()), 'required', gm.get('required'))
key = (gm.get('required') or list(gm['properties'].keys()))[0]
md = call("get_dataset_metadata", {key: "tn-exportation-huile-olive-conditionnee"}, "demo_olive_metadata.json")
dd = md.get('data', {}); print('dataset title', dd.get('title'), '| org', dd.get('organization'), '| licence', (md.get('source', {}).get('terms') or {}).get('licence'), '| modified', dd.get('last_modified'))
res = dd.get('resources', [])
for r in res: print('   res', r.get('id'), r.get('format'), r.get('name'), 'datastore', r.get('datastore_active'))
csv = next((r for r in res if (r.get('format') or '').upper() == 'CSV'), res[0] if res else None)
if csv:
    t = call("read_tabular_resource", {"resource_id": csv['id'], "limit": 40}, "demo_olive_rows.json")
    td = t.get('data', {}); print('table keys', list(td.keys()))
    print('columns', json.dumps(td.get('columns'), ensure_ascii=False)[:500])
    for row in (td.get('rows') or [])[:25]: print('   ', json.dumps(row, ensure_ascii=False)[:200])
    print('source', json.dumps(t.get('source'), ensure_ascii=False)[:500]); print('caveats', json.dumps(t.get('caveats'), ensure_ascii=False)[:400])
p.stdin.close(); p.terminate()

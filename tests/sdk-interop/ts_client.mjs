#!/usr/bin/env node
// Interoperability run of the official TypeScript MCP client (@modelcontextprotocol/client 2.x)
// against the tn-*-mcp programs, over stdio and over Streamable HTTP, with no outside network.
//
// The same check ids as python_client.py, as far as the TypeScript client allows. Differences:
//  * JSON Schema validity: the TS client has no meta-schema check (its validator is built with
//    validateSchema:false). `tools.*_schemas` here asks the SDK's own default validator to
//    compile every schema, which is what the client does before it validates a result.
//    Anything the SDK prints while doing so (Ajv warnings) is recorded in `sdk.warnings`.
//  * connect modes: `legacy` (initialize only) and `auto` (server/discover, fall back to
//    initialize) -- the TS client's `versionNegotiation.mode`; its default is `legacy`.
//
// Isolation: every start of a program happens inside `unshare -rn`. stdio: the client spawns
// `sh -c 'exec unshare -rn <program>'`. HTTP: this script must itself run inside `unshare -rn`
// with `lo` up (run.sh arranges it); it refuses to start servers otherwise.
//
// Usage: node ts_client.mjs --transport stdio|http [--programs DIR] [--node-modules DIR]
//                           [--out DIR] [--only a,b] [--modes auto,legacy] [--jobs N]
//                           [--rps N] [--burst N]
// Output: <out>/ts-<transport>.json  { meta, records:[{program,client,transport,mode,check,status,detail,data,ms}] }
// Exit status 1 when any check failed, 2 on refusal to run.

import { spawn, spawnSync } from 'node:child_process';
import { createServer, request as httpRequest } from 'node:http';
import { randomBytes } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { AsyncLocalStorage } from 'node:async_hooks';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const PROGRAMS = ['tn-agridata-mcp', 'tn-datagovtn-mcp', 'tn-environnement-mcp', 'tn-geo-mcp',
  'tn-ins-mcp', 'tn-interieur-mcp', 'tn-openculture-mcp', 'tn-opendata-mcp',
  'tn-publications-mcp', 'tn-transport-mcp'];
const CLIENT = 'ts';
const CALL_TIMEOUT = 120_000;
const UNLISTED_URI = 'ui://tn-gov-data/not-listed.html';
const SEARCH = ['search', { query: 'test' }];
// The call that needs a source, which has to fail with no network. `search` asks the portals,
// except in two programs: theirs reads the lists they ship, so another tool is called, and
// their `search` has to answer.
const PORTAL_TOOLS = {
  'tn-geo-mcp': ['read_grid_values', { layer: 'elevation', latitude: 36.8, longitude: 10.18 }],
  'tn-publications-mcp': ['list_publication_issues', { publication: 'finances/debt-service' }],
};

// ---- arguments -------------------------------------------------------------------------------
function parseArgs(argv) {
  const a = {
    transport: null,
    programs: process.env.TN_PROGRAMS_DIR ?? path.resolve(HERE, '../../target/x86_64-unknown-linux-musl/release'),
    nodeModules: process.env.TN_NODE_MODULES ?? (process.env.NODE_PATH ?? '').split(path.delimiter)[0] ?? '',
    out: process.env.TN_INTEROP_OUT ?? path.resolve('sdk-interop-out'),
    only: '', modes: 'auto,legacy', jobs: 4, rps: null, burst: null,
  };
  for (let i = 2; i < argv.length; i++) {
    const k = argv[i];
    const v = () => argv[++i];
    if (k === '--transport') a.transport = v();
    else if (k === '--programs') a.programs = v();
    else if (k === '--node-modules') a.nodeModules = v();
    else if (k === '--out') a.out = v();
    else if (k === '--only') a.only = v();
    else if (k === '--modes') a.modes = v();
    else if (k === '--jobs') a.jobs = Number(v());
    else if (k === '--rps') a.rps = Number(v());
    else if (k === '--burst') a.burst = Number(v());
    else { console.error(`unknown argument ${k}`); process.exit(2); }
  }
  if (!['stdio', 'http'].includes(a.transport)) { console.error('--transport stdio|http is required'); process.exit(2); }
  if (!a.nodeModules) { console.error('give --node-modules DIR (or TN_NODE_MODULES / NODE_PATH)'); process.exit(2); }
  return a;
}

// ---- namespace helpers -------------------------------------------------------------------------
function readNet(pid) {
  const dev = fs.readFileSync(`/proc/${pid}/net/dev`, 'utf8').split('\n').slice(2).filter(Boolean)
    .map((l) => l.split(':')[0].trim());
  const routes = fs.readFileSync(`/proc/${pid}/net/route`, 'utf8').split('\n').slice(1).filter((l) => l.trim());
  return { interfaces: dev, routes: routes.length };
}
const isolated = (pid) => { try { const n = readNet(pid); return [n.interfaces.length === 1 && n.interfaces[0] === 'lo' && n.routes === 0, JSON.stringify(n)]; } catch (e) { return [false, `cannot read /proc/${pid}/net: ${e.message}`]; } };

// Every start of the program logs one "starting" line with its pid; the last is the session's own process
// (in `auto` mode on stdio the SDK first starts, and ends, a sibling process for the probe).
function pidsFromLog(file) {
  const pids = [];
  try {
    for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
      if (line.includes('"message":"starting"')) pids.push(JSON.parse(line).pid);
    }
  } catch { /* log not there yet */ }
  return pids;
}

function programVersion(p) {
  const r = spawnSync('unshare', ['-rn', p, '--version'], { encoding: 'utf8', timeout: 20_000 });
  return (r.stdout ?? '').trim().split(/\s+/).pop();
}

const freePort = () => new Promise((res, rej) => { const s = createServer(); s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => res(p)); }); s.on('error', rej); });

function httpReq(port, method, p, headers = {}, body = null) {
  return new Promise((resolve, reject) => {
    const r = httpRequest({ host: '127.0.0.1', port, method, path: p, headers, timeout: 15_000 }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => resolve({ status: res.statusCode, headers: res.headers, body: Buffer.concat(chunks).toString('utf8').slice(0, 600) }));
    });
    r.on('error', reject);
    r.on('timeout', () => r.destroy(new Error('timeout')));
    if (body) r.write(body);
    r.end();
  });
}

// Everything the SDK prints (console.*) while a session runs is attributed to that session.
const SESSION = new AsyncLocalStorage();
for (const level of ['log', 'info', 'warn', 'error', 'debug']) {
  const orig = console[level].bind(console);
  console[level] = (...args) => {
    const store = SESSION.getStore();
    if (store) store.push(`console.${level}: ${args.map((x) => (typeof x === 'string' ? x : JSON.stringify(x))).join(' ')}`);
    else orig(...args);
  };
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const withTimeout = (p, ms, what) => Promise.race([p, new Promise((_, rej) => setTimeout(() => rej(new Error(`timeout after ${ms} ms: ${what}`)), ms))]);

function describeErr(e) {
  const parts = [`${e?.constructor?.name ?? typeof e}: ${e?.message ?? String(e)}`];
  if (e?.code !== undefined) parts.push(`code=${JSON.stringify(e.code)}`);
  if (e?.data !== undefined) parts.push(`data=${JSON.stringify(e.data)?.slice(0, 400)}`);
  if (e?.cause) parts.push(`cause=${e.cause?.message ?? e.cause}`);
  return parts.join(' ');
}

// ---- recording --------------------------------------------------------------------------------
// Wrap a transport so every JSON-RPC message out and in lands in `log`. Binding to the target keeps
// private fields working.
function recordTransport(t, log) {
  return new Proxy(t, {
    get(target, prop) {
      const v = target[prop];
      if (prop === 'send') return (msg, opts) => { log.push(['out', msg]); return target.send(msg, opts); };
      return typeof v === 'function' ? v.bind(target) : v;
    },
    set(target, prop, value) {
      if (prop === 'onmessage' && typeof value === 'function') {
        target[prop] = (msg, extra) => { log.push(['in', msg]); return value(msg, extra); };
      } else target[prop] = value;
      return true;
    },
  });
}

function handshakeFromWire(log) {
  const out = { sequence: [], asked: null, got: null, fell_back: false };
  const pending = new Map();
  for (const [dir, m] of log) {
    if (dir === 'out' && (m.method === 'initialize' || m.method === 'server/discover')) {
      const asked = m.params?.protocolVersion ?? m.params?._meta?.['io.modelcontextprotocol/protocolVersion'];
      pending.set(m.id, { method: m.method, asked });
      out.sequence.push({ method: m.method, asked });
    } else if (dir === 'in' && pending.has(m.id) && ('result' in m || 'error' in m)) {
      const p = pending.get(m.id); pending.delete(m.id);
      const got = 'error' in m ? { error: m.error } : p.method === 'initialize' ? m.result.protocolVersion : { supportedVersions: m.result.supportedVersions };
      const s = out.sequence.find((x) => x.method === p.method && !('got' in x));
      if (s) s.got = got;
    }
  }
  if (out.sequence.length) { out.asked = out.sequence[0].asked; out.got = out.sequence[0].got; out.fell_back = out.sequence.length > 1; }
  return out;
}

// ---- the checks -------------------------------------------------------------------------------------
class Results {
  constructor(program, transport, mode) { this.program = program; this.transport = transport; this.mode = mode; this.records = []; }
  add(check, status, detail, data = null, ms = null) {
    this.records.push({ program: this.program, client: CLIENT, transport: this.transport, mode: this.mode, check, status, detail, data, ms: ms === null ? null : Math.round(ms * 10) / 10 });
  }
  async run(check, fn) {
    const t0 = performance.now();
    try { const [status, detail, data] = await fn(); this.add(check, status, detail, data, performance.now() - t0); return data; }
    catch (e) { this.add(check, 'fail', describeErr(e), { stack: String(e?.stack ?? '').slice(0, 1200) }, performance.now() - t0); return null; }
  }
}

const textOf = (r) => (r.content ?? []).find((c) => c.type === 'text')?.text ?? null;
const shapeOf = (r) => ({ isError: !!r.isError, has_structuredContent: r.structuredContent !== undefined, content_types: (r.content ?? []).map((c) => c.type), text: textOf(r), _meta: r._meta ?? null });

async function exercise(c, R, wire, program, expectVersion, lib, extra = {}) {
  const { ProtocolError } = lib;
  const hs = handshakeFromWire(wire);
  const disc = c.getDiscoverResult?.();
  if (hs.asked === null && extra.stdinLog) {
    // stdio + auto: the SDK sends server/discover from a short-lived sibling process it spawns itself, outside
    // this transport, so the request is not on this wire. The command line tees the program's stdin to a file;
    // read the first handshake request from there.
    try {
      const lines = fs.readFileSync(extra.stdinLog, 'utf8').split('\n').filter(Boolean).map((l) => { try { return ['out', JSON.parse(l)]; } catch { return null; } }).filter(Boolean);
      const seq = handshakeFromWire(lines);
      if (seq.asked) { hs.sequence = seq.sequence; hs.asked = seq.asked; hs.got = disc ? { supportedVersions: disc.supportedVersions } : null; hs.note = `the probe ran on an SDK-spawned sibling process; asked is read from the program's stdin (tee), sequence there: ${JSON.stringify(seq.sequence.map((x) => x.method + '@' + x.asked))}`; }
    } catch (e) { hs.note = `could not read the stdin tee: ${e.message}`; }
  }
  const negotiated = c.getNegotiatedProtocolVersion?.();
  const era = c.getProtocolEra?.();

  await R.run('handshake.revision', async () => {
    const data = { ...hs, sdk_negotiated: negotiated, era };
    if (hs.fell_back) return ['fail', `client asked ${hs.asked} and fell back: ${JSON.stringify(hs.sequence)}; settled on ${negotiated} (${era})`, data];
    if (hs.note) data.note = hs.note;
    if (typeof hs.got === 'string') return [hs.got === hs.asked && negotiated === hs.asked ? 'pass' : 'fail', `asked ${hs.asked}, got ${hs.got}, SDK negotiated ${negotiated} (${era})`, data];
    return [negotiated === hs.asked ? 'pass' : 'fail', `asked ${hs.asked}, server answered ${JSON.stringify(hs.got)}; SDK negotiated ${negotiated} (${era})${hs.note ? ' [' + hs.note + ']' : ''}`, data];
  });
  await R.run('handshake.serverinfo', async () => {
    const si = c.getServerVersion();
    if (!si) return ['fail', 'no serverInfo on this connection', null];
    return [si.name === program && si.version === expectVersion ? 'pass' : 'fail', `name=${si.name} version=${si.version} (expected ${program} ${expectVersion})`, si];
  });
  await R.run('handshake.capabilities', async () => {
    const caps = c.getServerCapabilities() ?? {};
    return ['tools' in caps ? 'pass' : 'fail', `declared: ${JSON.stringify(caps)}`, caps];
  });
  await R.run('handshake.instructions', async () => {
    const n = (c.getInstructions() ?? '').length;
    return [n > 0 ? 'pass' : 'fail', `instructions length ${n} characters`, { length: n }];
  });

  let tools = [];
  await R.run('tools.list', async () => {
    const res = await withTimeout(c.listTools(), CALL_TIMEOUT, 'tools/list');
    tools = res.tools;
    const data = { count: tools.length, names: tools.map((t) => t.name), ttlMs: res.ttlMs ?? null, cacheScope: res.cacheScope ?? null, nextCursor: res.nextCursor ?? null };
    return [tools.length > 0 && !res.nextCursor ? 'pass' : 'fail', `${tools.length} tools; nextCursor=${res.nextCursor ?? null} ttlMs=${data.ttlMs} cacheScope=${data.cacheScope}`, data];
  });

  const schemaCheck = (kind) => async () => {
    if (!tools.length) return ['skipped', 'tools/list did not return tools', null];
    const bad = []; let n = 0;
    for (const t of tools) {
      const s = kind === 'input' ? t.inputSchema : t.outputSchema;
      if (!s) { bad.push(`${t.name}: no ${kind}Schema`); continue; }
      n++;
      try { lib.validator.getValidator(s); if (s.type !== 'object') bad.push(`${t.name}: type is ${JSON.stringify(s.type)}, not 'object'`); }
      catch (e) { bad.push(`${t.name}: ${e.message}`); }
    }
    return [bad.length ? 'fail' : 'pass', `${n}/${tools.length} ${kind}Schemas compile in the SDK's default validator (Ajv, Draft 2020-12 engine for a 2020-12 $schema; no meta-schema check)` + (bad.length ? '; ' + bad.join('; ') : ''), { bad }];
  };
  await R.run('tools.input_schemas', schemaCheck('input'));
  await R.run('tools.output_schemas', schemaCheck('output'));

  await R.run('ping', async () => {
    const modern = era === 'modern' || negotiated === '2026-07-28';
    try { await withTimeout(c.ping(), CALL_TIMEOUT, 'ping'); }
    catch (e) {
      if (modern && e?.code === 'METHOD_NOT_SUPPORTED_BY_PROTOCOL_VERSION') return ['skipped', `the TS client refuses to send ping on a 2026-07-28 connection, so it never reaches the program: ${describeErr(e)}`, { code: e.code }];
      if (modern && e?.code === -32601) return ['pass', `ping is removed at 2026-07-28; server answered ${e.code} ${JSON.stringify(e.message)}`, { code: e.code, message: e.message }];
      throw e;
    }
    return modern ? ['fail', 'ping answered on a 2026-07-28 connection', null] : ['pass', 'ping answered', null];
  });

  const names = new Set(tools.map((t) => t.name));
  if (names.has('list_portals')) {
    const h = {};
    await R.run('list_portals.call', async () => {
      h.r = await withTimeout(c.callTool({ name: 'list_portals', arguments: {} }, { timeout: CALL_TIMEOUT }), CALL_TIMEOUT, 'list_portals');
      const s = shapeOf(h.r); delete s.text;
      return [h.r.isError ? 'fail' : 'pass', `isError=${!!h.r.isError} content_types=${JSON.stringify(s.content_types)}`, s];
    });
    await R.run('list_portals.structured', async () => {
      if (!h.r) return ['skipped', 'list_portals call did not return', null];
      if (h.r.structuredContent === undefined) return ['fail', 'no structuredContent', null];
      // callTool already validated against the outputSchema (it throws otherwise); say so and check shape here.
      return [typeof h.r.structuredContent === 'object' ? 'pass' : 'fail', "structuredContent present; the SDK's callTool validated it against the outputSchema (it throws otherwise)", null];
    });
    await R.run('list_portals.text', async () => {
      if (!h.r) return ['skipped', 'list_portals call did not return', null];
      const texts = (h.r.content ?? []).filter((c2) => c2.type === 'text');
      if (!texts.length) return ['fail', `no text block; content types ${JSON.stringify((h.r.content ?? []).map((x) => x.type))}`, null];
      let same = null;
      try { same = JSON.stringify(JSON.parse(texts[0].text)) === JSON.stringify(h.r.structuredContent); } catch { same = null; }
      return ['pass', `${texts.length} text block(s), ${texts[0].text.length} chars; text parses to the same JSON as structuredContent: ${same}`, { text_equals_structured: same, chars: texts[0].text.length }];
    });
  } else for (const id of ['list_portals.call', 'list_portals.structured', 'list_portals.text']) R.add(id, 'skipped', `${program} has no list_portals tool`);

  await R.run('portal_tool.offline', async () => {
    const [name, args] = PORTAL_TOOLS[program] ?? SEARCH;
    if (!names.has(name)) return ['skipped', `no ${name} tool`, null];
    try {
      const r = await withTimeout(c.callTool({ name, arguments: args }, { timeout: CALL_TIMEOUT }), CALL_TIMEOUT, name);
      const s = { ...shapeOf(r), shape: 'result' };
      if (r.isError) return ['pass', `result with isError=true, SDK parsed it without complaint; text=${JSON.stringify(s.text)}`, s];
      // A program that ships a recorded catalogue may answer from it (the statistics server
      // does). That passes only when the answer itself says the portal failed.
      const status = Array.isArray(r.structuredContent?.source_status) ? r.structuredContent.source_status : [];
      const failed = status.filter((x) => x && x.status === 'failed').map((x) => x.source);
      if (failed.length) return ['pass', `result with isError=false that declares the failure: source_status marks ${JSON.stringify(failed)} failed; text=${JSON.stringify(String(s.text).slice(0, 200))}`, { ...s, failed_sources: failed }];
      return ['fail', `result with isError=false although the namespace has no network, and no source is marked failed; text=${JSON.stringify(String(s.text).slice(0, 300))}`, s];
    } catch (e) {
      if (e instanceof ProtocolError) return ['pass', `protocol error, parsed by the SDK as ProtocolError: ${describeErr(e)}`, { shape: 'protocol_error', code: e.code, message: e.message }];
      throw e;
    }
  });

  await R.run('search.shipped_lists', async () => {
    if (!PORTAL_TOOLS[program]) return ['skipped', `${program} asks its portals when it searches`, null];
    const r = await withTimeout(c.callTool({ name: SEARCH[0], arguments: SEARCH[1] }, { timeout: CALL_TIMEOUT }), CALL_TIMEOUT, 'search');
    return [r.isError ? 'fail' : 'pass', `search of the shipped lists: isError=${!!r.isError}`, shapeOf(r)];
  });

  const errShape = (label, call) => async () => {
    try {
      const r = await withTimeout(call(), CALL_TIMEOUT, label);
      const s = { ...shapeOf(r), shape: 'result' };
      return [r.isError ? 'pass' : 'fail', `${label}: result isError=${!!r.isError} text=${JSON.stringify(s.text)}`, s];
    } catch (e) {
      if (e instanceof ProtocolError) return ['pass', `${label}: protocol error ${describeErr(e)}`, { shape: 'protocol_error', code: e.code, message: e.message }];
      throw e;
    }
  };
  await R.run('error.unknown_tool', errShape('no_such_tool_xyz', () => c.callTool({ name: 'no_such_tool_xyz', arguments: {} }, { timeout: CALL_TIMEOUT })));
  await R.run('error.unknown_argument', async () => {
    const real = names.has('search') ? 'search' : [...names][0];
    if (!real) return ['skipped', 'no tools', null];
    const args = real === 'search' ? { ...SEARCH[1] } : {};
    args.bogus_argument = 1;
    return errShape(real, () => c.callTool({ name: real, arguments: args }, { timeout: CALL_TIMEOUT }))();
  });

  const declared = !!(c.getServerCapabilities() ?? {}).resources;
  if (declared) {
    const page = {};
    await R.run('resources.list', async () => {
      const res = await withTimeout(c.listResources(), CALL_TIMEOUT, 'resources/list');
      page.uris = res.resources.map((r) => r.uri);
      const data = res.resources.map((r) => ({ uri: r.uri, name: r.name, mimeType: r.mimeType }));
      return [res.resources.length ? 'pass' : 'fail', `${res.resources.length} listed: ${JSON.stringify(data)}`, { resources: data, nextCursor: res.nextCursor ?? null }];
    });
    await R.run('resources.read_page', async () => {
      if (!page.uris?.length) return ['skipped', 'nothing listed', null];
      const res = await withTimeout(c.readResource({ uri: page.uris[0] }), CALL_TIMEOUT, 'resources/read');
      const sizes = res.contents.map((x) => (x.text !== undefined ? { mimeType: x.mimeType, bytes: Buffer.byteLength(x.text, 'utf8'), kind: 'text' } : { mimeType: x.mimeType, bytes: Buffer.from(x.blob, 'base64').length, kind: 'blob' }));
      const ok = sizes.length && sizes.every((s) => s.mimeType && s.bytes > 0);
      return [ok ? 'pass' : 'fail', `${page.uris[0]}: ` + sizes.map((s) => `mimeType=${s.mimeType} bytes=${s.bytes} (${s.kind})`).join(', '), { uri: page.uris[0], contents: sizes }];
    });
    await R.run('resources.read_unlisted', async () => {
      try { const res = await withTimeout(c.readResource({ uri: UNLISTED_URI }), CALL_TIMEOUT, 'resources/read unlisted'); return ['fail', `read of an unlisted address returned ${res.contents.length} content block(s)`, null]; }
      catch (e) { if (e instanceof ProtocolError) return ['pass', `refused: ${describeErr(e)}`, { code: e.code, message: e.message }]; throw e; }
    });
  } else {
    for (const id of ['resources.list', 'resources.read_page', 'resources.read_unlisted']) R.add(id, 'skipped', 'resources capability not declared by this program');
    await R.run('resources.undeclared_probe', async () => {
      // The TS client refuses to send a request for an undeclared capability when enforcement is on,
      // so send the raw request to see what the program says.
      try { await withTimeout(c.request({ method: 'resources/list', params: {} }, lib.specSchema ?? undefined), CALL_TIMEOUT, 'resources/list undeclared'); return ['fail', 'resources/list answered although resources is not declared', null]; }
      catch (e) {
        // A 2026-07-28 request for a method the program does not serve is answered HTTP 404 with a
        // JSON-RPC -32601 body (COMPATIBILITY.md, "an unknown method"). The TypeScript client
        // reports that status as CLIENT_HTTP_NOT_IMPLEMENTED and keeps the body as text, so both
        // spellings of "not served" pass, and the detail says which one was seen.
        const notImplemented = e?.code === 'CLIENT_HTTP_NOT_IMPLEMENTED' && /"code":\s*-32601/.test(String(e?.data?.text ?? e?.message ?? ''));
        const how = notImplemented ? ' (HTTP 404 with a -32601 body, reported by the client as not implemented)' : '';
        return [e?.code === -32601 || notImplemented ? 'pass' : 'fail', `resources/list on an undeclared capability: ${describeErr(e)}${how}`, { code: e?.code }];
      }
    });
  }
}

const ALL = ['handshake.connect', 'handshake.revision', 'handshake.serverinfo', 'handshake.capabilities', 'handshake.instructions', 'tools.list', 'tools.input_schemas', 'tools.output_schemas', 'ping', 'list_portals.call', 'list_portals.structured', 'list_portals.text', 'portal_tool.offline', 'search.shipped_lists', 'error.unknown_tool', 'error.unknown_argument', 'resources.list', 'resources.read_page', 'resources.read_unlisted', 'env.isolation'];

async function connectAndRun({ lib, R, wire, mkTransport, mode, program, expectVersion, extra, onDone }) {
  const { Client } = lib;
  const t0 = performance.now();
  const client = new Client({ name: 'tn-interop-ts', version: '0.0.0' }, { versionNegotiation: { mode } });
  const transport = recordTransport(mkTransport(), wire);
  try {
    await withTimeout(client.connect(transport, { timeout: CALL_TIMEOUT }), CALL_TIMEOUT, 'connect');
  } catch (e) {
    R.add('handshake.connect', 'fail', describeErr(e), { stack: String(e?.stack ?? '').slice(0, 1200) }, performance.now() - t0);
    for (const id of ALL) if (id !== 'handshake.connect' && !R.records.some((r) => r.check === id)) R.add(id, 'skipped', 'connect failed');
    try { await client.close(); } catch { /* ignore */ }
    return false;
  }
  R.add('handshake.connect', 'pass', `connected in ${mode} mode, negotiated ${client.getNegotiatedProtocolVersion?.()}`, null, performance.now() - t0);
  await exercise(client, R, wire, program, expectVersion, lib, extra);
  if (onDone) await onDone(client);
  try { await withTimeout(client.close(), 15_000, 'close'); R.add('session.teardown', 'pass', 'client closed without error'); }
  catch (e) { R.add('session.teardown', 'fail', describeErr(e)); }
  return true;
}

async function runStdio(lib, prog, program, mode, work, expectVersion) {
  const R = new Results(program, 'stdio', mode);
  const logfile = path.join(work, `${program}.stdio.${mode}.stderr.log`);
  const stdinLog = path.join(work, `${program}.stdio.${mode}.stdin.log`);
  const home = path.join(work, `home-${program}-stdio-${mode}`); fs.mkdirSync(home, { recursive: true });
  const mk = () => new lib.StdioClientTransport({
    command: 'sh', args: ['-c', 'tee -a "$2" | unshare -rn "$0" 2>>"$1"', prog, logfile, stdinLog],
    // Many calls must be served: the stdio call rate is set out of the way (#530).
    env: { ...lib.getDefaultEnvironment(), HOME: home, XDG_CACHE_HOME: path.join(home, 'cache'),
      TN_MCP_STDIO_CALL_RPS: '1000000', TN_MCP_STDIO_CALL_BURST: '1000000' }, stderr: 'ignore' });
  const wire = [];
  await connectAndRun({ lib, R, wire, mkTransport: mk, mode, program, expectVersion, extra: { stdinLog },
    onDone: async () => { await R.run('env.isolation', async () => { const pids = pidsFromLog(logfile); const pid = pids.at(-1); if (!pid) return ['fail', "program's pid not found in its log", null]; const [ok, d] = isolated(pid); return [ok ? 'pass' : 'fail', `program pid ${pid}: ${d}; process starts for this connection: ${pids.length}`, { pid, starts: pids.length }]; }); } });
  return R.records;
}

async function runHttp(lib, prog, program, mode, work, expectVersion, a) {
  const R = new Results(program, 'http', mode);
  const port = await freePort();
  const token = randomBytes(32).toString('hex');
  const home = path.join(work, `home-${program}-http-${mode}`); fs.mkdirSync(home, { recursive: true });
  const logfile = path.join(work, `${program}.http.${mode}.stderr.log`);
  const logfd = fs.openSync(logfile, 'a');
  const env = { PATH: process.env.PATH ?? '/usr/bin:/bin', HOME: home, XDG_CACHE_HOME: path.join(home, 'cache'), TN_MCP_TRANSPORT: 'http', TN_MCP_BIND: `127.0.0.1:${port}`, TN_MCP_TOKEN: token };
  if (a.rps !== null) env.TN_MCP_RPS = String(a.rps);
  if (a.burst !== null) env.TN_MCP_BURST = String(a.burst);
  const srv = spawn(prog, [], { env, stdio: ['ignore', logfd, logfd] });  // inherits this process's namespace
  let exited = null; srv.on('exit', (code, sig) => { exited = { code, sig }; });
  const t0 = performance.now();
  try {
    let ready = null;
    const deadline = Date.now() + 20_000;
    while (Date.now() < deadline && !exited) { try { ready = await httpReq(port, 'GET', '/readyz'); break; } catch { await sleep(100); } }
    if (!ready) {
      R.add('handshake.connect', 'fail', `server did not become ready (exit=${JSON.stringify(exited)}); see ${path.basename(logfile)}`, null, performance.now() - t0);
      for (const id of ALL) if (id !== 'handshake.connect') R.add(id, 'skipped', 'server did not start');
      return R.records;
    }
    await R.run('http.readyz', async () => [ready.status === 200 ? 'pass' : 'fail', `GET /readyz without token -> ${ready.status} ${JSON.stringify(ready.body.slice(0, 200))}`, ready]);
    await R.run('env.isolation', async () => { const [ok, d] = isolated(srv.pid); const [ok2, d2] = isolated(process.pid); return [ok && ok2 ? 'pass' : 'fail', `server pid ${srv.pid}: ${d}; client pid ${process.pid}: ${d2}`, null]; });
    await R.run('http.auth_refused', async () => {
      const body = JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'server/discover', params: {} });
      const hdr = { 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream' };
      const none = await httpReq(port, 'POST', '/mcp', hdr, body);
      const wrong = await httpReq(port, 'POST', '/mcp', { ...hdr, Authorization: 'Bearer ' + 'x'.repeat(64) }, body);
      return [none.status === 401 && wrong.status === 401 ? 'pass' : 'fail', `no token -> ${none.status}, wrong token -> ${wrong.status}`, { no_token: none, wrong_token: wrong }];
    });
    const wire = [];
    const httpLog = [];
    const fetchLogged = async (url, init) => {
      let rpc = null;
      try { const b = JSON.parse(init?.body ?? 'null'); if (b) rpc = b.method + (['tools/call', 'resources/read'].includes(b.method) ? ` ${b.params?.name ?? b.params?.uri ?? ''}` : ''); } catch { /* not JSON */ }
      const res = await fetch(url, init);
      httpLog.push({ method: init?.method ?? 'GET', rpc, status: res.status, content_type: res.headers.get('content-type'), session_id: res.headers.get('mcp-session-id') });
      return res;
    };
    const mk = () => new lib.StreamableHTTPClientTransport(new URL(`http://127.0.0.1:${port}/mcp`), { requestInit: { headers: { Authorization: `Bearer ${token}` } }, fetch: fetchLogged });
    await connectAndRun({ lib, R, wire, mkTransport: mk, mode, program, expectVersion });
    // `ping` on 2026-07-28 and `resources/list` on a program without resources are sent on purpose to a method the
    // program does not serve; their 4xx is listed apart (and reported as a finding), not counted as a disallowed answer.
    const provoked = httpLog.filter((e) => ['ping', 'resources/list'].includes(e.rpc) && e.status >= 400 && e.status < 500);
    const bad = httpLog.filter((e) => !(e.status >= 200 && e.status < 300) && !(e.method === 'GET' && e.status === 405) && !provoked.includes(e));
    R.add('http.responses', bad.length ? 'fail' : 'pass', `${httpLog.length} responses; (method,status) ${JSON.stringify([...new Set(httpLog.map((e) => `${e.method} ${e.status}`))])}; provoked (unserved methods sent on purpose): ${JSON.stringify(provoked.map((e) => [e.method, e.status]))}; disallowed: ${JSON.stringify(bad.map((e) => [e.method, e.status, e.rpc]))}`, { log: httpLog });
    // `initialize` opens one session (revisions before 2026-07-28); without it there is none.
    const sess = [...new Set(httpLog.filter((e) => e.session_id).map((e) => e.session_id))];
    const expected = httpLog.some((e) => e.rpc === 'initialize' && e.status === 200) ? 1 : 0;
    R.add('http.session', sess.length === expected ? 'pass' : 'fail', `${sess.length} distinct Mcp-Session-Id in the answers, expected ${expected}`, { session_ids: sess.slice(0, 3) });
  } finally {
    const t1 = performance.now();
    if (exited === null) {
      srv.kill('SIGTERM');
      const end = Date.now() + 30_000;
      while (exited === null && Date.now() < end) await sleep(20);
      if (exited === null) { srv.kill('SIGKILL'); R.add('http.shutdown', 'fail', 'no exit within 30 s of SIGTERM; killed'); }
      else R.add('http.shutdown', exited.code === 0 ? 'pass' : 'fail', `SIGTERM -> exit ${exited.code} (signal ${exited.sig}) after ${Math.round(performance.now() - t1)} ms`, exited, performance.now() - t1);
    } else R.add('http.shutdown', 'fail', `server already exited with ${JSON.stringify(exited)}`);
    fs.closeSync(logfd);
  }
  return R.records;
}

// ---- main -------------------------------------------------------------------------------------------
async function main() {
  const a = parseArgs(process.argv);
  const nm = path.resolve(a.nodeModules);
  const mcp = (f) => pathToFileURL(path.join(nm, '@modelcontextprotocol', 'client', 'dist', f)).href;
  const core = await import(mcp('index.mjs'));
  const stdio = await import(mcp('stdio.mjs'));
  const ajv = await import(mcp('validators/ajv.mjs'));
  const lib = { Client: core.Client, ProtocolError: core.ProtocolError, StreamableHTTPClientTransport: core.StreamableHTTPClientTransport,
    StdioClientTransport: stdio.StdioClientTransport, getDefaultEnvironment: stdio.getDefaultEnvironment,
    validator: new ajv.AjvJsonSchemaValidator(), LATEST: core.LATEST_PROTOCOL_VERSION };
  const pkg = JSON.parse(fs.readFileSync(path.join(nm, '@modelcontextprotocol', 'client', 'package.json'), 'utf8'));
  const corePkg = (() => { try { return JSON.parse(fs.readFileSync(path.join(nm, '@modelcontextprotocol', 'core', 'package.json'), 'utf8')).version; } catch { return null; } })();

  if (a.transport === 'http') {
    const [ok, d] = isolated(process.pid);
    if (!ok) { console.error(`ts_client: --transport http must run inside \`unshare -rn\` with only lo and no routes (${d}). Refusing.`); process.exit(2); }
    try { const p = await freePort(); if (!p) throw new Error('no port'); } catch (e) { console.error(`ts_client: loopback is not up inside the namespace: ${e.message}. Run loopback_up.py first.`); process.exit(2); }
  }
  fs.mkdirSync(a.out, { recursive: true });
  const work = fs.mkdtempSync(path.join(a.out, `ts-${a.transport}-`));
  const want = a.only ? a.only.split(',') : null;
  const names = PROGRAMS.filter((p) => !want || want.includes(p) || want.includes(p.replace('tn-', '').replace('-mcp', '')));
  const modes = a.modes.split(',');
  const jobs = [];
  for (const p of names) for (const m of modes) jobs.push([p, m]);
  const all = [];
  let next = 0;
  const worker = async () => {
    while (next < jobs.length) {
      const [program, mode] = jobs[next++];
      const prog = path.join(a.programs, program);
      let recs;
      if (!fs.existsSync(prog)) { const R = new Results(program, a.transport, mode); R.add('handshake.connect', 'fail', `program not found: ${prog}`); recs = R.records; }
      else {
        const ev = programVersion(prog);
        const captured = [];
        try { recs = await SESSION.run(captured, () => (a.transport === 'stdio' ? runStdio(lib, prog, program, mode, work, ev) : runHttp(lib, prog, program, mode, work, ev, a))); recs.push({ program, client: CLIENT, transport: a.transport, mode, check: 'sdk.warnings', status: 'pass', detail: captured.length ? `${captured.length} line(s) printed by the SDK: ${[...new Set(captured)].slice(0, 4).join(' || ')}` : 'none', data: { lines: captured }, ms: null }); }
        catch (e) { const R = new Results(program, a.transport, mode); R.add('session.run', 'fail', describeErr(e), { stack: String(e?.stack).slice(0, 1200) }); recs = R.records; }
      }
      all.push(...recs);
      const bad = recs.filter((r) => r.status === 'fail').map((r) => r.check);
      console.log(`[ts/${a.transport}/${mode}] ${program}: ${recs.filter((r) => r.status === 'pass').length} pass, ${bad.length} fail ${JSON.stringify(bad)}`);
    }
  };
  await Promise.all(Array.from({ length: Math.max(1, a.jobs) }, worker));
  all.sort((x, y) => (x.program + x.mode + x.check).localeCompare(y.program + y.mode + y.check));
  const meta = { client: CLIENT, sdk: `@modelcontextprotocol/client ${pkg.version}`, core: corePkg ? `@modelcontextprotocol/core ${corePkg}` : null, node: process.version, transport: a.transport, modes, rps: a.rps, burst: a.burst, generated: new Date().toISOString() };
  fs.writeFileSync(path.join(a.out, `ts-${a.transport}.json`), JSON.stringify({ meta, records: all }, null, 1));
  process.exit(all.some((r) => r.status === 'fail') ? 1 : 0);
}

main().catch((e) => { console.error(e); process.exit(2); });

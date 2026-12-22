// The MCP Inspector command line against the programs, over stdio (#511).
//
//   node inspector.mjs OUT_DIR PROGRAM...
//
// `run.sh` calls it with the path of each of the eight programs, inside its network
// namespace. For each program, and for each of the two protocol eras the Inspector can be
// told to negotiate, it runs the Inspector up to three times:
//
//   mcp-inspector --cli --protocol-era ERA -e KEY=VALUE... --method initialize --format json PROGRAM
//   mcp-inspector --cli --protocol-era ERA -e KEY=VALUE... --method tools/list --format json PROGRAM
//   mcp-inspector --cli --protocol-era ERA -e KEY=VALUE... --method tools/call --tool-name list_portals --format json PROGRAM
//
// That is the syntax `mcp-inspector --cli --help` prints for version 2.20.0: `inspector-cli
// [options] [target...]`, where the target is the command of a stdio server, `-e` sets a
// variable in the server's environment, and `--format json` puts one JSON object on
// standard output.
//
// What is checked, per program and era:
//   initialize  the Inspector exits 0; `serverInfo.name` is the program's name and
//               `serverInfo.version` the one `PROGRAM --version` prints; the protocol
//               version is 2025-11-25 for `legacy` and 2026-07-28 for `modern`;
//   tools/list  the Inspector exits 0; the tool names are exactly the lines of the golden
//               file that lists the program: tests/conformance/golden/tool-surface.txt for
//               the recommended servers, single-portal-surface.txt beside it for the
//               single-portal programs;
//   tools/call  only where the program has `list_portals`, the one tool that answers with
//               no portal: the Inspector exits 0, the result is not an error, it lists at
//               least one portal, and no portal is reported `available`, which would mean
//               that the run reached one.
// The Inspector also prints a one-line count of what its schema portability lint found in
// the tool schemas. The line is recorded. An error in it fails the check (#516: a table
// cell declared as a bare `true`); a warning does not, because the warnings are nullable
// fields written as a type list such as ["string","null"], a spelling these schemas keep.
//
// Nothing is contacted: the run is inside a network namespace, and the program is given
// proxy variables that point at a closed local port. The Inspector's own files go under
// OUT_DIR, because its home directory is set to a directory there.
//
// Writes OUT_DIR/inspector.json and, under OUT_DIR/inspector/PROGRAM/, the standard output
// and standard error of every call. Exit status: 0 when every check held, 1 when one did
// not, 2 when the Inspector could not be run or on a usage problem.

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const INSPECTOR = join(HERE, 'node_modules', '.bin', 'mcp-inspector');
const GOLDEN = join(HERE, '..', 'conformance', 'golden');

/** The eras asked for, and the protocol version each one is expected to settle on. */
const ERAS = [
  { era: 'legacy', protocolVersion: '2025-11-25' },
  { era: 'modern', protocolVersion: '2026-07-28' },
];

/** The one tool that answers with no portal reachable; the CKAN programs have it. */
const OFFLINE_TOOL = 'list_portals';

/** What the program is started with: stdio, and no way out of the machine. */
const SERVER_ENVIRONMENT = [
  'TN_MCP_TRANSPORT=stdio',
  // Many calls must be served: the stdio call rate is set out of the way (#530).
  'TN_MCP_STDIO_CALL_RPS=1000000',
  'TN_MCP_STDIO_CALL_BURST=1000000',
  'HTTPS_PROXY=http://127.0.0.1:9',
  'HTTP_PROXY=http://127.0.0.1:9',
  'ALL_PROXY=http://127.0.0.1:9',
  'RUST_LOG=warn',
];

/** The tool names a golden file lists for one program, sorted; null when it lists none. */
function goldenTools(program) {
  for (const file of ['tool-surface.txt', 'single-portal-surface.txt']) {
    const names = readFileSync(join(GOLDEN, file), 'utf8')
      .split('\n')
      .filter((line) => line !== '' && !line.startsWith('#'))
      .map((line) => line.split(' '))
      .filter(([server]) => server === program)
      .map(([, tool]) => tool);
    if (names.length > 0) return { file, names: names.sort() };
  }
  return null;
}

function inspect(program, era, method, directory, home, options = []) {
  const stem = join(directory, `${era}-${method.replace('/', '-')}`);
  const run = spawnSync(
    process.execPath,
    [INSPECTOR, '--cli', '--protocol-era', era, ...SERVER_ENVIRONMENT.flatMap((pair) => ['-e', pair]), '--method', method, ...options, '--format', 'json', program],
    { env: { PATH: process.env.PATH, HOME: home }, encoding: 'utf8', timeout: 120_000, maxBuffer: 64 * 1024 * 1024 },
  );
  writeFileSync(`${stem}.json`, run.stdout ?? '');
  writeFileSync(`${stem}.stderr.txt`, run.stderr ?? '');
  let result = null;
  try {
    result = JSON.parse(run.stdout).result ?? null;
  } catch {
    result = null;
  }
  return { status: run.status, signal: run.signal, error: run.error?.message, result, stderr: run.stderr ?? '' };
}

function checkProgram(path, out, home) {
  const program = basename(path);
  const directory = join(out, 'inspector', program);
  mkdirSync(directory, { recursive: true });
  const golden = goldenTools(program);
  const reported = spawnSync(path, ['--version'], { env: { PATH: process.env.PATH, HOME: home }, encoding: 'utf8', timeout: 30_000 });
  const version = (reported.stdout ?? '').trim().split(' ')[1] ?? '';
  const record = { program, version, golden_file: golden?.file ?? null, expected_tools: golden?.names ?? [], eras: [], result: 'pass' };
  if (!golden) record.result = 'error';

  for (const { era, protocolVersion } of ERAS) {
    const row = { era, protocol_version: null, tools: null, portals: null, schema_note: null, ok: false, problems: [], failed_to_run: false };

    const first = inspect(path, era, 'initialize', directory, home);
    if (first.status !== 0 || !first.result) {
      row.failed_to_run = true;
      row.problems.push(`initialize: the Inspector exited ${first.status ?? first.signal ?? first.error} with no result`);
    } else {
      row.protocol_version = first.result.protocolVersion ?? null;
      const info = first.result.serverInfo ?? {};
      if (info.name !== program) row.problems.push(`serverInfo.name is ${JSON.stringify(info.name)}`);
      if (info.version !== version) row.problems.push(`serverInfo.version is ${JSON.stringify(info.version)}, and --version prints ${JSON.stringify(version)}`);
      if (row.protocol_version !== protocolVersion) row.problems.push(`protocol version ${row.protocol_version}, where ${protocolVersion} is expected`);
    }

    const second = inspect(path, era, 'tools/list', directory, home);
    if (second.status !== 0 || !Array.isArray(second.result?.tools)) {
      row.failed_to_run = true;
      row.problems.push(`tools/list: the Inspector exited ${second.status ?? second.signal ?? second.error} with no tool list`);
    } else {
      row.tools = second.result.tools.map((tool) => tool.name).sort();
      const expected = new Set(record.expected_tools);
      const listed = new Set(row.tools);
      const missing = record.expected_tools.filter((name) => !listed.has(name));
      const extra = row.tools.filter((name) => !expected.has(name));
      if (missing.length > 0) row.problems.push(`not listed: ${missing.join(', ')}`);
      if (extra.length > 0) row.problems.push(`not in the golden file: ${extra.join(', ')}`);
      if (row.tools.length !== listed.size) row.problems.push('a tool name is listed twice');
      row.schema_note = /^Schema portability: (.*)$/m.exec(second.stderr)?.[1] ?? null;
      const schemaErrors = Number(/^(\d+) errors?\b/.exec(row.schema_note ?? '')?.[1] ?? 0);
      if (schemaErrors > 0) row.problems.push(`the Inspector's schema check reports ${schemaErrors} error${schemaErrors === 1 ? '' : 's'} in the tool schemas (run it with --strict to read them)`);
    }

    if (record.expected_tools.includes(OFFLINE_TOOL)) {
      const third = inspect(path, era, 'tools/call', directory, home, ['--tool-name', OFFLINE_TOOL]);
      const portals = third.result?.structuredContent?.data;
      if (third.status !== 0 || !third.result) {
        row.failed_to_run = true;
        row.problems.push(`tools/call ${OFFLINE_TOOL}: the Inspector exited ${third.status ?? third.signal ?? third.error} with no result`);
      } else if (third.result.isError === true || !Array.isArray(portals) || portals.length === 0) {
        row.problems.push(`tools/call ${OFFLINE_TOOL}: an error result, or no portal listed`);
      } else {
        row.portals = portals.map((portal) => ({ portal: portal.id ?? null, reachability: portal.reachability ?? null }));
        const reached = row.portals.filter((portal) => portal.reachability === 'available').map((portal) => portal.portal);
        if (reached.length > 0) row.problems.push(`${OFFLINE_TOOL} reports a portal that answered (${reached.join(', ')}): the run was not offline`);
      }
    }

    row.ok = row.problems.length === 0;
    if (row.failed_to_run) record.result = 'error';
    else if (!row.ok && record.result === 'pass') record.result = 'fail';
    record.eras.push(row);
  }
  return record;
}

function main(argv) {
  const [out, ...programs] = argv;
  if (!out || programs.length === 0) {
    console.error('usage: node inspector.mjs OUT_DIR PROGRAM...');
    return 2;
  }
  if (!existsSync(INSPECTOR)) {
    console.error(`inspector: ${INSPECTOR} is missing; run npm ci in ${HERE}`);
    return 2;
  }
  const home = join(resolve(out), 'inspector', 'home');
  mkdirSync(home, { recursive: true });
  const records = programs.map((path) => {
    const record = checkProgram(resolve(path), resolve(out), home);
    for (const row of record.eras) {
      const tools = row.tools ? `${row.tools.length} tool names` : 'no tool list';
      const called = row.portals ? `, ${OFFLINE_TOOL} answered` : '';
      console.log(`inspector: ${record.program} ${row.era}: ${row.protocol_version ?? 'no handshake'}, ${tools}${called}, ${row.ok ? 'as the golden file' : row.problems.join('; ')}`);
    }
    return record;
  });
  writeFileSync(join(out, 'inspector.json'), `${JSON.stringify(records, null, 2)}\n`);
  if (records.some((record) => record.result === 'error')) return 2;
  return records.some((record) => record.result === 'fail') ? 1 : 0;
}

process.exitCode = main(process.argv.slice(2));

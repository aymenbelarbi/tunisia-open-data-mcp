// Turn what `run.sh` left in its output directory into `summary.json` and `report.md` (#511).
//
//   node summarize.mjs OUT_DIR
//
// It reads, for each run listed in OUT_DIR/runs.tsv, the suite's own `checks.json` files,
// the baseline the run was given, the suite's exit status and the subject's, then
// OUT_DIR/environment.tsv and, when the Inspector was run, OUT_DIR/inspector.json. It
// contacts nothing.
//
// How a check is counted. The suite writes one row per check result, with a status:
// SUCCESS, FAILURE, WARNING, INFO or SKIPPED. A row is "baselined" when its
// `scenario:check-id` is in the run's baseline. The suite treats a WARNING as a failure
// when it compares a run with a baseline, so this does as well: a warning outside the
// baseline fails the run. Two more things fail it:
//   stale   a baselined check passed (the suite exits 1 for this too);
//   unused  a baselined check did not fail and did not pass: it was not run, or was
//           skipped. The suite tolerates that; this does not, so that a run's baseline
//           holds only the entries that apply to it.
//
// Exit status: 0 when every run is clean; 1 when a check failed or warned outside the
// baseline, a baseline entry is stale or unused, or a check of the Inspector part did not
// hold; 2 when a run did not complete, a subject did not stop with status 0, or the files
// do not agree with the suite's own output.

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { readBaseline } from './baseline.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));

/** Order of severity the suite uses when one check id has several rows. */
const RANK = { FAILURE: 3, WARNING: 2, SUCCESS: 1 };

function readTsv(path) {
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => line.split('\t'));
}

/** `server-<scenario>-<timestamp>` to `<scenario>`, as the suite itself strips it. */
function scenarioOf(directory) {
  return directory.replace(/-\d{4}-\d{2}-\d{2}T[\d-]+Z$/, '').replace(/^server-/, '');
}

/** The version of a package as it is installed here, which is the one that ran. */
function installedVersion(name) {
  const manifest = join(HERE, 'node_modules', name, 'package.json');
  return existsSync(manifest) ? JSON.parse(readFileSync(manifest, 'utf8')).version : 'not installed';
}

function summarizeRun(out, [subject, kind, resources, revision, state, suiteExit, subjectExit]) {
  const directory = join(out, 'suite', subject, revision);
  const run = {
    subject,
    kind,
    resources: resources === 'with-resources',
    revision,
    scenarios: 0,
    checks: 0,
    passed: 0,
    failed_baselined: 0,
    failed_not_baselined: 0,
    warnings_baselined: 0,
    warnings_not_baselined: 0,
    info: 0,
    skipped: 0,
    baseline_entries: 0,
    not_baselined: [],
    stale: [],
    unused: [],
    suite_exit: state === 'ran' ? Number(suiteExit) : null,
    subject_exit: Number(subjectExit),
    problems: [],
    result: 'error',
  };
  if (state !== 'ran') {
    run.problems.push(`the subject did not start (exit status ${subjectExit}): see ${join(directory, 'server.log')}`);
    return run;
  }
  // Asked to stop with SIGTERM once the suite is done, a subject drains and exits 0.
  if (run.subject_exit !== 0) run.problems.push(`the subject exited ${subjectExit} when it was stopped`);

  const baseline = readBaseline(join(directory, 'baseline.yml'));
  run.problems.push(...baseline.problems);
  const baselined = new Map(baseline.entries.map((entry) => [entry.check, entry]));
  run.baseline_entries = baselined.size;

  // Every row of every scenario, and the most severe status of each check.
  const worst = new Map();
  const results = join(directory, 'results');
  const scenarios = existsSync(results) ? readdirSync(results).sort() : [];
  for (const name of scenarios) {
    const file = join(results, name, 'checks.json');
    if (!existsSync(file)) {
      run.problems.push(`${file} is missing`);
      continue;
    }
    run.scenarios += 1;
    const scenario = scenarioOf(name);
    for (const row of JSON.parse(readFileSync(file, 'utf8'))) {
      const key = `${scenario}:${row.id}`;
      const listed = baselined.has(key);
      run.checks += 1;
      if (row.status === 'SUCCESS') run.passed += 1;
      else if (row.status === 'FAILURE') run[listed ? 'failed_baselined' : 'failed_not_baselined'] += 1;
      else if (row.status === 'WARNING') run[listed ? 'warnings_baselined' : 'warnings_not_baselined'] += 1;
      else if (row.status === 'INFO') run.info += 1;
      else if (row.status === 'SKIPPED') run.skipped += 1;
      else run.problems.push(`${key} has the status ${row.status}, which this does not know`);
      if (row.status === 'INFO') continue;
      const rank = RANK[row.status] ?? 0;
      const seen = worst.get(key);
      if (seen === undefined || rank >= seen.rank) {
        worst.set(key, { rank, status: row.status, message: row.errorMessage ?? row.details?.message ?? '' });
      }
    }
  }
  for (const [key, row] of worst) {
    if (row.rank >= RANK.WARNING && !baselined.has(key)) {
      run.not_baselined.push({ check: key, status: row.status, message: String(row.message).replace(/\s+/g, ' ').trim() });
    }
  }
  for (const [key, entry] of baselined) {
    const row = worst.get(key);
    if (row?.status === 'SUCCESS') run.stale.push({ check: key, source: entry.source });
    else if (!row || row.rank < RANK.WARNING) run.unused.push({ check: key, source: entry.source, status: row?.status ?? 'not run' });
  }
  run.not_baselined.sort((a, b) => a.check.localeCompare(b.check));

  // The suite's own count and verdict must agree with this reading of its files.
  const console_ = existsSync(join(directory, 'suite.txt')) ? readFileSync(join(directory, 'suite.txt'), 'utf8') : '';
  const total = /Total: (\d+) passed, (\d+) failed/.exec(console_);
  const failed = run.failed_baselined + run.failed_not_baselined;
  if (run.checks === 0) run.problems.push('the suite wrote no check');
  if (!total) run.problems.push('the suite printed no total');
  else if (Number(total[1]) !== run.passed || Number(total[2]) !== failed) {
    run.problems.push(`the suite printed ${total[1]} passed and ${total[2]} failed; its files hold ${run.passed} and ${failed}`);
  }
  const suiteSaysClean = run.suite_exit === 0;
  const filesSayClean = run.not_baselined.length === 0 && run.stale.length === 0;
  if (suiteSaysClean !== filesSayClean) {
    run.problems.push(`the suite exited ${run.suite_exit}, and its files show ${run.not_baselined.length} checks outside the baseline and ${run.stale.length} stale entries`);
  }

  if (run.problems.length > 0) run.result = 'error';
  else if (filesSayClean && run.unused.length === 0) run.result = 'pass';
  else run.result = 'fail';
  return run;
}

function cell(text) {
  return String(text).replace(/\|/g, '\\|');
}

function table(header, rows) {
  return [`| ${header.join(' | ')} |`, `|${header.map(() => '---').join('|')}|`, ...rows.map((row) => `| ${row.map(cell).join(' | ')} |`)].join('\n');
}

/** What the Inspector's `tools/call list_portals` showed, for the report's table. */
function calledCell(program, era) {
  if (!program.expected_tools.includes('list_portals')) return 'not a tool of this program';
  if (!era.portals) return 'no answer';
  return `answered; ${era.portals.map((portal) => `${portal.portal} ${portal.reachability}`).join(', ')}`;
}

function report(summary) {
  const lines = [];
  lines.push('# Official conformance run');
  lines.push('');
  lines.push(
    `Written by \`tests/official-conformance/run.sh\`. The run started at ${summary.started_at} and ended at ${summary.finished_at}. ` +
      `Suite: \`${summary.suite.package}\` ${summary.suite.version}. ` +
      `Inspector: \`${summary.inspector.package}\` ${summary.inspector.version}. Node ${summary.node}. ` +
      `The check of the network namespace printed: \`${summary.isolation}\`.`,
  );
  lines.push('');
  lines.push(`Result: **${summary.result}**. ${summary.result_reason}`);
  lines.push('');
  lines.push(
    'A check is one result row the suite wrote. "Baselined" means the check is in the baseline of that run, ' +
      'with the reason it does not apply. A warning outside the baseline fails a run, as a failure does. ' +
      'A baseline entry is stale when its check passed and unused when its check did not run.',
  );

  for (const revision of summary.revisions) {
    lines.push('');
    lines.push(`## Suite at ${revision.label}`);
    lines.push('');
    const rows = summary.runs
      .filter((run) => run.revision === revision.id)
      .map((run) => [
        `\`${run.subject}\``,
        summary.versions[run.subject] ?? '',
        run.checks,
        run.passed,
        run.failed_baselined,
        run.failed_not_baselined,
        run.warnings_baselined,
        run.warnings_not_baselined,
        run.info + run.skipped,
        run.stale.length + run.unused.length,
        run.result,
      ]);
    lines.push(
      table(
        [
          'Subject',
          'Version',
          'Checks',
          'Passed',
          'Failed, baselined',
          'Failed, not baselined',
          'Warnings, baselined',
          'Warnings, not baselined',
          'Info or skipped',
          'Baseline entries stale or unused',
          'Result',
        ],
        rows,
      ),
    );
  }

  lines.push('');
  lines.push('## Checks outside the baseline');
  lines.push('');
  // One row per check and message, with the runs it was seen in grouped by subject.
  const outside = new Map();
  for (const run of summary.runs) {
    for (const item of run.not_baselined) {
      const key = `${item.check}\t${item.status}\t${item.message}`;
      if (!outside.has(key)) outside.set(key, new Map());
      const subjects = outside.get(key);
      if (!subjects.has(run.subject)) subjects.set(run.subject, []);
      subjects.get(run.subject).push(run.revision);
    }
  }
  if (outside.size === 0) lines.push('None.');
  else {
    lines.push(
      table(
        ['Check', 'Status', 'What the suite reported', 'Runs', 'Where'],
        [...outside.entries()].sort().map(([key, subjects]) => {
          const [check, status, message] = key.split('\t');
          const runs = [...subjects.values()].reduce((sum, revisions) => sum + revisions.length, 0);
          const where = [...subjects.entries()].map(([subject, revisions]) => `\`${subject}\` (${revisions.join(', ')})`);
          return [`\`${check}\``, status, message, runs, where.join(', ')];
        }),
      ),
    );
  }

  lines.push('');
  lines.push('## Baseline entries that are stale or unused');
  lines.push('');
  const leftovers = summary.runs.flatMap((run) => [
    ...run.stale.map((item) => [`\`${run.subject}\``, run.revision, `\`${item.check}\``, 'stale: the check passed', `\`${item.source}\``]),
    ...run.unused.map((item) => [`\`${run.subject}\``, run.revision, `\`${item.check}\``, `unused: ${item.status}`, `\`${item.source}\``]),
  ]);
  if (leftovers.length === 0) lines.push('None.');
  else lines.push(table(['Subject', 'Revision', 'Entry', 'Why', 'File'], leftovers));

  const problems = [
    ...summary.runs.flatMap((run) => run.problems.map((problem) => [`\`${run.subject}\` at ${run.revision}`, problem])),
    ...summary.problems.map((problem) => ['the run', problem]),
  ];
  if (problems.length > 0) {
    lines.push('');
    lines.push('## What did not complete');
    lines.push('');
    lines.push(table(['Where', 'Problem'], problems));
  }

  lines.push('');
  lines.push('## MCP Inspector command line, over stdio');
  lines.push('');
  if (!summary.inspector_runs) lines.push('Not run.');
  else {
    lines.push(
      table(
        ['Program', 'Era', 'Protocol version', 'Tools listed', 'Tools in the golden file', '`list_portals` called', 'Result', "The Inspector's schema note"],
        summary.inspector_runs.flatMap((program) =>
          program.eras.map((era) => [
            `\`${program.program}\``,
            era.era,
            era.protocol_version ?? '',
            era.tools?.length ?? '',
            program.expected_tools.length,
            calledCell(program, era),
            era.ok ? 'as expected' : era.problems.join('; '),
            era.schema_note ?? '',
          ]),
        ),
      ),
    );
  }
  lines.push('');
  return lines.join('\n');
}

function main(argv) {
  if (argv.length !== 1) {
    console.error('usage: node summarize.mjs OUT_DIR');
    return 2;
  }
  const [out] = argv;
  const runs = readTsv(join(out, 'runs.tsv')).map((row) => summarizeRun(out, row));
  const versions = Object.fromEntries(readTsv(join(out, 'versions.tsv')));
  const environment = Object.fromEntries(readTsv(join(out, 'environment.tsv')));

  // The Inspector part: absent when no program was selected, otherwise it must have left
  // its file.
  const problems = [];
  const inspectorFile = join(out, 'inspector.json');
  let inspectorRuns = null;
  if (environment.inspector_exit !== 'not-run') {
    if (existsSync(inspectorFile)) inspectorRuns = JSON.parse(readFileSync(inspectorFile, 'utf8'));
    else problems.push(`the Inspector step exited ${environment.inspector_exit} and left no ${inspectorFile}`);
  }
  for (const program of inspectorRuns ?? []) {
    if (program.result !== 'error') continue;
    const reasons = program.eras.flatMap((era) => era.problems.map((problem) => `${era.era}: ${problem}`));
    problems.push(`the Inspector could not be run against ${program.program}: ${reasons.join('; ') || 'no golden file lists it'}`);
  }
  if (runs.length === 0) problems.push('no subject was run');

  const incomplete = runs.filter((run) => run.result === 'error').length;
  const failed = runs.filter((run) => run.result === 'fail').length;
  const outside = runs.reduce((sum, run) => sum + run.not_baselined.length, 0);
  const leftover = runs.reduce((sum, run) => sum + run.stale.length + run.unused.length, 0);
  const inspectorFailed = (inspectorRuns ?? []).filter((program) => program.result === 'fail').length;

  let result = 'pass';
  let reason = `Suite runs: ${runs.length}. None has a check outside its baseline or a baseline entry left over.`;
  if (incomplete > 0 || problems.length > 0) {
    result = 'error';
    reason = `Suite runs: ${runs.length}, of which ${incomplete} did not complete. Other problems: ${problems.length}.`;
  } else if (failed > 0 || inspectorFailed > 0) {
    result = 'fail';
    reason =
      `Suite runs: ${runs.length}, of which ${failed} have a check outside the baseline or a baseline entry left over. ` +
      `Checks outside a baseline: ${outside}. Baseline entries stale or unused: ${leftover}.`;
  }
  if (inspectorRuns) reason += ` Programs with an Inspector check that did not hold: ${inspectorFailed} of ${inspectorRuns.length}.`;

  const labels = { '2025-11-25': '`--spec-version 2025-11-25`', '2026-07-28': 'the default revision (2026-07-28, no `--spec-version`)' };
  const revisionIds = [...new Set(runs.map((run) => run.revision))].sort();
  const summary = {
    started_at: environment.started_at,
    finished_at: environment.finished_at,
    suite: { package: '@modelcontextprotocol/conformance', version: installedVersion('@modelcontextprotocol/conformance') },
    inspector: { package: '@modelcontextprotocol/inspector', version: installedVersion('@modelcontextprotocol/inspector') },
    node: environment.node,
    isolation: environment.isolation,
    programs_directory: environment.programs,
    fixture: environment.fixture,
    result,
    result_reason: reason,
    problems,
    revisions: revisionIds.map((id) => ({ id, label: labels[id] ?? id })),
    versions,
    runs,
    inspector_runs: inspectorRuns,
  };
  writeFileSync(join(out, 'summary.json'), `${JSON.stringify(summary, null, 2)}\n`);
  writeFileSync(join(out, 'report.md'), report(summary));
  console.log(`summarize: ${result}. ${reason}`);
  console.log(`summarize: wrote ${join(out, 'summary.json')} and ${join(out, 'report.md')}`);
  return { pass: 0, fail: 1, error: 2 }[result];
}

process.exitCode = main(process.argv.slice(2));

// The baseline files of the official conformance run: read them, check them, and put
// together the baseline of one run (#511).
//
// The files are in `baseline/<revision>/`, in the suite's own `--expected-failures` format,
// one check per entry with its reason as a comment. Four files per revision:
//
//   every-subject.yml      every run gets it;
//   programs.yml           a run of one of the eight programs gets it; a run of the fixture
//                          does not, because the fixture has the diagnostic tools it lists;
//   with-resources.yml     a run of a program that declares `resources` gets it;
//   without-resources.yml  a run of a subject that does not declare `resources` gets it.
//
// So each run is given exactly the entries that apply to it, and an entry is written once
// for each reason it has. `run.sh` passes the result to the suite and `summarize.mjs` reads
// it back; a baselined check that passes, or does not run, fails the run.
//
//   node baseline.mjs compose REVISION program|fixture with-resources|without-resources
//       prints one run's baseline on standard output
//   node baseline.mjs check
//       reads every file and exits 1 when one breaks a rule, 0 otherwise
//
// The rules, which `tests/conformance/tests/official_conformance.rs` holds as well: a file
// is comment lines, blank lines, one `server:` line and entries of the form
//   `  - scenario:check-id # a: reason`
// where the letter is the group of the reason (a, b or c; `every-subject.yml` spells them
// out); no check is listed twice in the files one run gets.

import { readFileSync, readdirSync, realpathSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));

/** Where the baseline files are. */
export const BASELINE_DIR = join(HERE, 'baseline');

/** The files of one revision, in the order a run's baseline lists them. */
export const SCOPES = ['every-subject', 'programs', 'with-resources', 'without-resources'];

const ENTRY = /^ {2}- ([a-z0-9-]+:[a-z0-9-]+) # ([abc]): (\S.*)$/;

/** The comment that, in a baseline written for one run, names where entries came from. */
const FROM = '# from ';

/**
 * Read one baseline file, or one baseline `run.sh` wrote from them.
 * Returns `{ entries: [{ check, group, reason, source, line }], problems: [string] }`.
 */
export function readBaseline(path) {
  const entries = [];
  const problems = [];
  const file = relative(HERE, path);
  // In a baseline `run.sh` wrote, a `# from <file>` line names the file the entries
  // under it were taken from.
  let source = file;
  let header = 0;
  const seen = new Set();
  readFileSync(path, 'utf8')
    .split('\n')
    .forEach((text, index) => {
      const line = index + 1;
      if (text.startsWith(FROM)) source = text.slice(FROM.length);
      if (text === '' || text.startsWith('#')) return;
      if (text === 'server:') {
        header += 1;
        if (entries.length > 0) problems.push(`${file}:${line}: \`server:\` comes after an entry`);
        return;
      }
      const match = ENTRY.exec(text);
      if (!match) {
        problems.push(`${file}:${line}: not a comment, \`server:\`, or \`  - scenario:check-id # a: reason\``);
        return;
      }
      const [, check, group, reason] = match;
      if (header === 0) problems.push(`${file}:${line}: an entry comes before \`server:\``);
      if (seen.has(check)) problems.push(`${file}:${line}: ${check} is listed twice`);
      seen.add(check);
      entries.push({ check, group, reason, source, line });
    });
  if (header !== 1) problems.push(`${file}: ${header} \`server:\` lines, where there is exactly one`);
  return { entries, problems };
}

/** The revisions that have baseline files, sorted. */
export function revisions() {
  return readdirSync(BASELINE_DIR, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();
}

/** The scopes one run gets. `program` is false for the fixture. */
export function scopesFor({ program, resources }) {
  return SCOPES.filter((scope) => {
    if (scope === 'programs') return program;
    if (scope === 'with-resources') return resources;
    if (scope === 'without-resources') return !resources;
    return true;
  });
}

/** One run's entries and every problem found on the way. */
export function compose(revision, subject) {
  const entries = [];
  const problems = [];
  const first = new Map();
  for (const scope of scopesFor(subject)) {
    const file = readBaseline(join(BASELINE_DIR, revision, `${scope}.yml`));
    problems.push(...file.problems);
    for (const entry of file.entries) {
      const earlier = first.get(entry.check);
      if (earlier) {
        problems.push(`${entry.source}:${entry.line}: ${entry.check} is also in ${earlier.source}:${earlier.line}, and one run gets both files`);
        continue;
      }
      first.set(entry.check, entry);
      entries.push(entry);
    }
  }
  return { entries, problems };
}

/** A run's baseline as the text of an `--expected-failures` file. */
export function render(entries) {
  const lines = [
    '# The baseline of one run, written by tests/official-conformance/run.sh from the files',
    '# named below. Do not edit it: change those files.',
    'server:',
  ];
  let source = '';
  for (const entry of entries) {
    if (entry.source !== source) lines.push(`${FROM}${entry.source}`);
    source = entry.source;
    lines.push(`  - ${entry.check} # ${entry.group}: ${entry.reason}`);
  }
  return `${lines.join('\n')}\n`;
}

/** Every combination of files a run can get: the fixture declares no resources. */
export const SUBJECT_KINDS = [
  { program: true, resources: true },
  { program: true, resources: false },
  { program: false, resources: false },
];

function main(argv) {
  const [command, revision, kind, group] = argv;
  if (command === 'check' && argv.length === 1) {
    const problems = new Set();
    let entries = 0;
    for (const each of revisions()) {
      for (const scope of SCOPES) entries += readBaseline(join(BASELINE_DIR, each, `${scope}.yml`)).entries.length;
      for (const subject of SUBJECT_KINDS) compose(each, subject).problems.forEach((problem) => problems.add(problem));
    }
    for (const problem of problems) console.error(`baseline: ${problem}`);
    console.error(`baseline: ${entries} entries in ${revisions().length} revisions, ${problems.size} problems`);
    return problems.size === 0 ? 0 : 1;
  }
  const kinds = { program: true, fixture: false };
  const groups = { 'with-resources': true, 'without-resources': false };
  if (command === 'compose' && argv.length === 4 && revisions().includes(revision) && kind in kinds && group in groups) {
    const subject = { program: kinds[kind], resources: groups[group] };
    const { entries, problems } = compose(revision, subject);
    if (problems.length > 0) {
      for (const problem of problems) console.error(`baseline: ${problem}`);
      return 1;
    }
    process.stdout.write(render(entries));
    return 0;
  }
  console.error(
    `usage: node baseline.mjs compose REVISION program|fixture with-resources|without-resources\n` +
      `       node baseline.mjs check\n` +
      `       revisions: ${revisions().join(', ')}`,
  );
  return 2;
}

// Run as a script, not imported: the module's own path is a real path, so compare with one.
if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = main(process.argv.slice(2));
}

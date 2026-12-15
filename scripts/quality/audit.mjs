import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { parse } from '@ast-grep/napi';
import { inspect, loadSources } from './architecture.mjs';
import { checkScope, git } from './files.mjs';
import { layer } from './layers.mjs';

// Follow only direct uses. A separate decoder or a typed SDK can own validation.
function probesJson(call) {
  const fn = call.field('function');
  if (
    fn?.text() !== 'JSON.parse' &&
    !(fn?.field('property')?.text() === 'json' && call.field('arguments')?.text() === '()')
  )
    return false;
  let value = call;
  while (
    ['await_expression', 'parenthesized_expression', 'non_null_expression'].includes(
      value.parent()?.kind(),
    )
  )
    value = value.parent();
  const use = value.parent();
  switch (use?.kind()) {
    case 'member_expression':
      // Chaining an error handler on the returned Promise reads no payload.
      if (
        value === call &&
        fn?.field('property')?.text() === 'json' &&
        ['then', 'catch', 'finally'].includes(use.field('property')?.text())
      )
        return false;
      return use.field('object')?.id() === value.id();
    case 'subscript_expression':
      return use.field('object')?.id() === value.id();
    case 'for_in_statement':
      return use.field('right')?.id() === value.id();
    case 'spread_element':
      return true;
    case 'as_expression':
      return !use.text().endsWith(' as unknown');
    case 'variable_declarator':
    case 'assignment_expression':
      return ['array_pattern', 'object_pattern'].includes(
        (use.field('name') ?? use.field('left'))?.kind(),
      );
    default:
      return false;
  }
}

// Keep literals and property names intact. Simple parameter renames and formatting
// should not hide a duplicated policy such as a URL host check.
function fingerprint(fn) {
  const body = fn.field('body');
  if (!body || body.text().length < 30 || body.text().length > 1200) return;
  const args = (fn.field('parameters') ?? fn.field('parameter'))?.text();
  if (!args || !/^(?:\([\w$,\s]*\)|[\w$]+)$/.test(args)) return;
  const params = args.match(/[\w$]+/g) ?? [];
  const tokens = [params.length];
  function visit(node) {
    if (node.kind() === 'comment') return;
    const children = node.children();
    if (children.length) return children.forEach(visit);
    const index = node.kind() === 'identifier' ? params.indexOf(node.text()) : -1;
    tokens.push(index < 0 ? node.text() : index);
  }
  visit(body);
  return JSON.stringify(tokens);
}

function scan(file, source, helpers, report) {
  const root = parse(file.endsWith('.tsx') ? 'Tsx' : 'TypeScript', source).root();
  const nodes = (kind) => root.findAll({ rule: { kind } });
  for (const call of nodes('call_expression')) {
    if (probesJson(call)) report('boundary', call, 'Validate the JSON shape before using it.');
  }
  for (const kind of ['function_declaration', 'function_expression', 'arrow_function']) {
    for (const fn of nodes(kind)) {
      const name = fn.field('name') ?? fn.parent()?.field('name');
      if (name?.kind() !== 'identifier') continue;
      const key = fingerprint(fn);
      if (!key) continue;
      const first = helpers.get(key);
      if (!first) helpers.set(key, { file, line: fn.range().start.line + 1, name: name.text() });
      else if (first.file !== file)
        report(
          'duplicate',
          fn,
          `Compare ${name.text()} with ${first.name} at ${first.file}:${first.line} before sharing it.`,
        );
    }
  }
}

function letter(issues) {
  if (issues.some((item) => item.rule === 'architecture')) return 'F';
  if (!issues.length) return 'A';
  if (issues.length === 1) return 'B';
  if (issues.length <= 3) return 'C';
  return 'D';
}

const domain = (file) => file.split('/')[0];
export function audit(sources, previous, scope) {
  const findings = [];
  const helpers = new Map();
  const grades = {};
  for (const message of inspect(sources, scope)) {
    const [, file, line, detail] = message.match(/^(.+?):(\d+) (.+)$/);
    findings.push({ rule: 'architecture', file, line: Number(line), detail });
  }
  for (const file of [...sources.keys()].sort()) {
    const area = domain(file);
    grades[area] ??= { files: 0 };
    grades[area].files++;
    if (!/\.[cm]?[jt]sx?$/.test(file) || layer(file) === 'tests') continue;
    scan(file, sources.get(file), helpers, (rule, node, detail) =>
      findings.push({ rule, file, line: node.range().start.line + 1, detail }),
    );
  }
  for (const [area, grade] of Object.entries(grades)) {
    const issues = findings.filter((item) => domain(item.file) === area);
    grade.count = issues.length;
    grade.letter = letter(issues);
    const prior = previous?.grades[area];
    grade.delta = prior ? grade.count - prior.count : null;
  }
  findings.sort(
    (a, b) => a.rule.localeCompare(b.rule) || a.file.localeCompare(b.file) || a.line - b.line,
  );
  return { grades, findings };
}

function lastReport(path) {
  if (!existsSync(path)) return;
  const report = JSON.parse(readFileSync(path, 'utf8'));
  if (
    !report?.grades ||
    typeof report.grades !== 'object' ||
    Array.isArray(report.grades) ||
    Object.values(report.grades).some(
      (grade) => !Number.isSafeInteger(grade?.count) || grade.count < 0,
    )
  )
    throw Error(`Invalid grade history in ${path}. Move it aside to start a new baseline.`);
  return report;
}

export function saveAudit(sources, path) {
  const result = audit(sources, lastReport(path));
  mkdirSync(dirname(path), { recursive: true });
  const tmp = `${path}.${process.pid}.tmp`;
  writeFileSync(tmp, `${JSON.stringify(result, null, 2)}\n`);
  renameSync(tmp, path);
  return result;
}

// Before a commit, check the index. A deletion can also break an untouched
// caller. Editing the policy itself requires checking the entire graph.
function check(staged) {
  const changed =
    staged &&
    new Set(
      git('diff', '--cached', '--name-only', '--no-renames', '-z').split('\0').filter(Boolean),
    );
  const full =
    !changed ||
    ['architecture', 'layers', 'audit', 'files'].some((name) =>
      changed.has('scripts/quality/' + name + '.mjs'),
    );
  const scope = checkScope(process.argv);
  const { findings } = audit(loadSources(staged, scope), undefined, scope);
  const errors = findings.filter(
    ({ file, rule, detail }) =>
      rule !== 'duplicate' &&
      (full ||
        changed.has(file) ||
        (detail.startsWith('missing module ') &&
          changed.has(detail.slice('missing module '.length)))),
  );
  for (const { file, line, detail } of errors) console.error(file + ':' + line + ' ' + detail);
  if (errors.length) process.exitCode = 1;
  else console.log('Architecture and data boundary checks passed.');
}
if (import.meta.main && process.argv.includes('--check')) {
  check(process.argv.includes('--staged'));
} else if (import.meta.main) {
  const path = 'out/quality/grades.json';
  const { grades, findings } = saveAudit(loadSources(), path);
  for (const [name, { letter, count, delta }] of Object.entries(grades)) {
    const change = delta === null ? 'baseline' : `${delta >= 0 ? '+' : ''}${delta}`;
    console.log(`${name}  ${letter}  ${count} ${count === 1 ? 'finding' : 'findings'} (${change})`);
  }
  for (const { rule, file, line, detail } of findings.slice(0, 10))
    console.log(`${file}:${line} [${rule}] ${detail}`);
  console.log(`Full report in ${path}`);
  if (findings.some((f) => f.rule !== 'duplicate')) process.exitCode = 1;
}

import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { basename, join, relative, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const rook = 'engine/rook';
const usage = `Usage:
  node scripts/fast.mjs plan [--base REF] [--crate] [FILES...]
  node scripts/fast.mjs test [--base REF] [--crate] [FILES...]
  node scripts/fast.mjs wasm [DIRECTORY]`;

function sources(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.rs'))
    .map((entry) => relative(dir, join(entry.parentPath, entry.name)).replaceAll('\\', '/'));
}

const segments = (file) => file.replace(/\.rs$/, '').split('/');
const stem = (word) => word.replace(/s$/, '');
const within = (file, module) =>
  file === `${module.join('/')}.rs` || file.startsWith(`${module.join('/')}/`);

export function filters(file, files, hasTests) {
  const module = segments(file);
  const tested = files.filter(hasTests);
  if (['lib', 'main', 'tests'].includes(module.join('/'))) return [];
  if (module.includes('tests')) {
    const select = within.bind(null);
    return tested.some((other) => select(other, module)) ? [`${module.join('::')}::`] : [];
  }
  const found = new Set();
  if (tested.some((other) => within(other, module))) found.add(`${module.join('::')}::`);
  const topics = tested.filter((other) => other.startsWith('tests/')).map(segments);
  for (const word of module.toReversed()) {
    const matches = topics.filter((topic) =>
      topic.slice(1).some((part) => stem(part) === stem(word)),
    );
    for (const topic of matches) {
      const end = topic.findIndex((part, index) => index > 0 && stem(part) === stem(word));
      found.add(`${topic.slice(0, end + 1).join('::')}::`);
    }
    if (matches.length) break;
  }
  const all = [...found];
  return all.filter((one) => !all.some((other) => other !== one && one.startsWith(other))).sort();
}

export function plan(paths, { crate: whole = false, dir: base = root } = {}) {
  const crates = new Map();
  const scripts = new Set();
  const skipped = [];
  let simulation = false;
  for (const path of paths) {
    const source = path.match(/^engine\/rook\/(crates|apps)\/([^/]+)\/(.+)$/);
    if (source) {
      const [, group, name, rest] = source;
      const dir = join(base, rook, group, name);
      if (!existsSync(join(dir, 'Cargo.toml'))) {
        skipped.push(path);
        continue;
      }
      const entry = crates.get(name) ?? { lib: new Set(), tests: new Set(), whole };
      crates.set(name, entry);
      entry.kind = existsSync(join(dir, 'src/lib.rs')) ? '--lib' : '--bins';
      const integration = rest.match(/^tests\/([^/]+)\.rs$/);
      if (integration && existsSync(join(dir, rest))) {
        entry.tests.add(integration[1]);
        continue;
      }
      const src = join(dir, 'src');
      const files = sources(src);
      const inside = rest.startsWith('src/') ? rest.slice(4) : '';
      const chosen = files.includes(inside)
        ? filters(inside, files, (file) => /#\[test\]/.test(readFileSync(join(src, file), 'utf8')))
        : [];
      if (chosen.length) for (const one of chosen) entry.lib.add(one);
      else entry.whole = true;
      continue;
    }
    if (/^web\/(?:host\/|vendor\/|build\.sh$|link\.py$|host\.js$|[^/]+\.rs$|decoder\/)/.test(path))
      simulation = true;
    else if (/^scripts\/.+\.mjs$/.test(path)) {
      const test = path.replace(/(?:\.test)?\.mjs$/, '.test.mjs');
      if (existsSync(join(base, test))) scripts.add(test);
      else skipped.push(path);
    } else skipped.push(path);
  }
  const commands = [];
  for (const [name, entry] of [...crates].sort()) {
    const run = ['cargo', 'test', '--locked', '-p', name];
    if (entry.whole || entry.lib.size)
      commands.push([...run, entry.kind, ...(entry.whole ? [] : ['--', ...[...entry.lib].sort()])]);
    if (entry.tests.size)
      commands.push([...run, ...[...entry.tests].sort().flatMap((test) => ['--test', test])]);
  }
  if (scripts.size) commands.push(['node', '--test', ...[...scripts].sort()]);
  return { commands, simulation, skipped };
}

function git(...args) {
  const result = spawnSync('git', ['-C', root, ...args], {
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  if (result.status !== 0) throw Error(result.stderr.trim());
  return result.stdout.split('\0').filter(Boolean);
}

const changed = (ref) => [
  ...new Set([
    ...git('diff', '--name-only', '--no-renames', '-z', ref),
    ...git('ls-files', '--others', '--exclude-standard', '-z'),
  ]),
];

export function environment(env) {
  const { CARGO_INCREMENTAL: _, ...rest } = env;
  return rest;
}

function run([command, ...args], cwd, env = {}) {
  const start = performance.now();
  console.error(`$ ${[command, ...args].join(' ')}`);
  const result = spawnSync(command, args, {
    cwd,
    stdio: 'inherit',
    env: { ...environment(process.env), ...env },
  });
  if (result.error) throw result.error;
  console.error(`${((performance.now() - start) / 1000).toFixed(1)} s`);
  return result.status ?? 1;
}

function parse(args) {
  const options = { ref: 'HEAD', crate: false, files: [] };
  for (let index = 0; index < args.length; index++) {
    if (args[index] === '--crate') options.crate = true;
    else if (args[index] === '--base' && args[index + 1]) options.ref = args[++index];
    else if (args[index].startsWith('--')) throw Error(usage);
    else options.files.push(relative(root, resolve(args[index])).replaceAll('\\', '/'));
  }
  return options;
}

function main([verb, ...args]) {
  if (verb === 'wasm' && args.length < 2) {
    const out = resolve(args[0] ?? join(root, 'out/fast-sim'));
    return run(['bash', join(root, 'web/build.sh'), out], root, { FAST: '1' });
  }
  if (verb !== 'plan' && verb !== 'test') throw Error(usage);
  const options = parse(args);
  const files = options.files.length ? options.files : changed(options.ref);
  const { commands, simulation, skipped } = plan(files, options);
  for (const path of skipped) console.error(`no fast test for ${path}`);
  if (simulation) console.error('simulation changed: node scripts/fast.mjs wasm');
  if (!commands.length) {
    console.error('no tests selected');
    return 1;
  }
  let status = 0;
  const builder = '/data/runner/studio/build.sh';
  for (const command of commands) {
    const cwd = command[0] === 'cargo' ? join(root, rook) : root;
    if (command[0] === 'cargo' && existsSync(builder)) command[0] = builder;
    if (verb === 'plan') console.log(command.join(' '));
    else status = run(command, cwd) || status;
  }
  return status;
}

if (process.argv[1] && basename(process.argv[1]) === 'fast.mjs' && import.meta.main) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 2;
  }
}

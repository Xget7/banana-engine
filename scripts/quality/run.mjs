import { spawnSync } from 'node:child_process';
import { lstatSync, readFileSync, writeFileSync } from 'node:fs';
import { format } from '@wasm-fmt/shfmt';
import { checkTypography } from './design.mjs';
import { checkScope, files, source } from './files.mjs';
import { formatMarkdown } from './markdown.mjs';
import { rustEnv } from './toolchain.mjs';

const [mode, ...paths] = process.argv.slice(2);
if (!['check', 'fix', 'files', 'turn', 'verify'].includes(mode))
  throw Error('Expected check, fix, files, turn or verify');
const fix = mode !== 'check' && mode !== 'verify';
const scope = mode === 'check' ? checkScope(paths) : undefined;
const targets = (mode === 'check' || mode === 'fix' ? files(false, scope) : paths).filter(
  (p) => source(p) && lstatSync(p, { throwIfNoEntry: false })?.isFile(),
);
const select = (pattern) => targets.filter((p) => pattern.test(p));
function run(cmd, ...args) {
  const { status, error } = spawnSync(cmd, args, { stdio: 'inherit', env: rustEnv });
  if (error) console.error(error.message);
  if (status !== 0) process.exitCode = 1;
}
const write = (flag) => (fix ? [flag] : []);
const scripts = select(/\.(?:[cm]?js|jsx|tsx?|css|html|json)$/);
if (scripts.length)
  run(
    'node_modules/.bin/biome',
    'check',
    ...write('--write'),
    '--error-on-warnings',
    '--diagnostic-level=warn',
    ...scripts,
  );
for (const file of select(/^player\/.*\.css$/)) {
  for (const issue of checkTypography(file, readFileSync(file, 'utf8'))) {
    console.error(issue);
    process.exitCode = 1;
  }
}
const luau = select(/\.luau$/);
if (luau.length)
  run(
    'node_modules/.bin/stylua',
    '--verify',
    ...(fix ? [] : ['--check', '--output-format', 'Summary']),
    ...luau,
  );
const shell = select(/\.sh$|^scripts\/hooks\/(pre-commit|commit-msg)$/);
for (const file of [...shell, ...select(/\.md$/)]) {
  const before = readFileSync(file, 'utf8');
  const after = file.endsWith('.md') ? formatMarkdown(before) : format(before, file, { indent: 2 });
  if (before === after) continue;
  if (fix) writeFileSync(file, after);
  else {
    console.error(file + ' needs formatting');
    process.exitCode = 1;
  }
}
if (shell.length) run('shellcheck', '-x', '-P', 'SCRIPTDIR', ...shell);
const py = select(/\.py$/);
if (py.length) {
  run('uvx', 'ruff@0.17.7', 'check', '--select', 'E4,E7,E9,F,B,I,UP,SIM', ...write('--fix'), ...py);
  run('uvx', 'ruff@0.17.7', 'format', ...(fix ? [] : ['--check']), ...py);
}
const rust = select(/\.rs$/);
if (rust.length)
  run(
    'rustfmt',
    '--edition',
    '2024',
    '--config',
    'skip_children=true',
    ...(fix ? [] : ['--check']),
    ...rust,
  );
for (const [crate, inputs] of [
  ['player/model-inspect', /^player\/model-inspect\/.*\.(rs|toml)$/],
  ['web/lod-bake', /^web\/(?:lod-bake\/.*|mesh_lod(?:\/.*)?)\.(?:rs|toml)$/],
]) {
  if (!select(inputs).length) continue;
  run(
    'cargo',
    'clippy',
    '--locked',
    '--manifest-path',
    `${crate}/Cargo.toml`,
    '--all-targets',
    '--no-deps',
    '--',
    '-D',
    'warnings',
  );
  if (crate === 'web/lod-bake')
    run('cargo', 'test', '--locked', '--release', '--manifest-path', `${crate}/Cargo.toml`);
}
if (
  select(/^web\/(draw\/|mesh_lod[./]|checks\/graphics\/features\.sh|graphics-check\.sh)/).length ||
  paths.some((path) =>
    /^(engine\/rook\/crates\/rook-(render|scene)\/|web\/render-lab\/experiments\/.*\.patch$)/.test(
      path,
    ),
  )
)
  run('bash', 'web/checks/graphics/features.sh');
if (mode === 'check')
  run(process.execPath, 'scripts/quality/cargo.mjs', ...(scope ? ['--scope=' + scope] : []));
if (mode !== 'files')
  run(
    process.execPath,
    'scripts/quality/audit.mjs',
    '--check',
    ...(scope ? ['--scope=' + scope] : []),
  );

import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { formatMarkdown } from '../quality/markdown.mjs';
import { rustEnv } from '../quality/toolchain.mjs';

const mark = /[\u00b7\u2014]/;
const checkMark = (where, line) => {
  if (mark.test(line)) find(where, 'remove the middle dot or em dash');
};
const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
const git = (...args) =>
  execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
const theirs = (path) =>
  /(^|\/)(vendor|fixtures|resources|node_modules)\//.test(path) ||
  /(^|\/)CHANGELOG\.md$/.test(path) ||
  /\.lock$/.test(path);
const findings = [];
const find = (where, what) => findings.push(`${where}: ${what}`);

function added(base) {
  const files = new Map();
  let file = null;
  for (const line of git(
    'diff',
    ...(base ? [base, 'HEAD'] : ['--cached']),
    '--unified=0',
    '--src-prefix=a/',
    '--dst-prefix=b/',
    '--no-color',
    '--diff-filter=AMRC',
    '--no-ext-diff',
  ).split('\n')) {
    if (line.startsWith('+++ ')) {
      file = line.startsWith('+++ b/') ? line.slice(6) : null;
      if (file) files.set(file, new Set());
      continue;
    }
    const hunk = line.match(/^@@ -\S+ \+(\d+)(?:,(\d+))? @@/);
    if (hunk && file) {
      const from = +hunk[1],
        count = hunk[2] === undefined ? 1 : +hunk[2];
      for (let n = from; n < from + count; n++) files.get(file).add(n);
    }
  }
  return files;
}

/** The package and workspace a Rust file belongs to: its nearest Cargo.toml with a [package]. */
function crateOf(path) {
  for (let dir = dirname(join(root, path)); dir.startsWith(root); dir = dirname(dir)) {
    const manifest = join(dir, 'Cargo.toml');
    if (!existsSync(manifest)) continue;
    const name = readFileSync(manifest, 'utf8').match(/^\[package\][^[]*?^name\s*=\s*"([^"]+)"/ms);
    if (name) return { name: name[1], dir };
  }
  return null;
}

function changes(base) {
  const files = added(base),
    rust = [];
  for (const [path, lines] of files) {
    if (theirs(path)) continue;
    const text = git('show', (base ? 'HEAD:' : ':') + path);
    if (text.includes('\0')) continue;
    text.split('\n').forEach((line, i) => {
      if (!lines.has(i + 1)) return;
      const where = `${path}:${i + 1}`;
      checkMark(where, line);
      if (
        (/\.(?:rs|[cm]?js|jsx|tsx?|css)$/.test(path) && /^\s*\/(?:\/|\*)/.test(line)) ||
        (/\.(?:sh|py)$/.test(path) && /^\s*#(?!!)/.test(line)) ||
        (/\.luau?$/.test(path) && /^\s*--(?!!)/.test(line))
      )
        find(where, 'remove the new code comment');
    });
    if (path.endsWith('.md') && formatMarkdown(text, lines) !== text)
      find(path, 'put each sentence on its own line');
    if (path.endsWith('.rs')) rust.push(path);
  }
  if (!base && rust.length) {
    const fmt = spawnSync(
      'rustfmt',
      [
        '--check',
        '--edition',
        '2024',
        '--config',
        'skip_children=true',
        ...rust.map((path) => join(root, path)),
      ],
      { cwd: root, encoding: 'utf8', env: rustEnv },
    );
    if (fmt.error) find('rustfmt', 'not found on PATH or in ~/.cargo/bin; install it with rustup');
    else if (fmt.status)
      find(
        'rustfmt',
        `these files are not formatted; run rustfmt on them:\n${fmt.stdout
          .split('\n')
          .filter((line) => line.startsWith('Diff in'))
          .join('\n')}`,
      );
    // Rook's gate holds clippy's warnings as errors; the crates this commit touches are held to it here.
    const rook = join(root, 'engine/rook');
    const crates = [
      ...new Set(
        rust
          .map(crateOf)
          .filter((c) => c?.dir.startsWith(rook + '/'))
          .map((c) => c.name),
      ),
    ];
    if (crates.length && !findings.length) {
      const clippy = spawnSync(
        existsSync('/data/runner/studio/build.sh') ? '/data/runner/studio/build.sh' : 'cargo',
        [
          'clippy',
          '--quiet',
          ...crates.flatMap((name) => ['-p', name]),
          '--all-targets',
          '--',
          '-D',
          'warnings',
        ],
        { cwd: rook, encoding: 'utf8', stdio: ['ignore', 'ignore', 'pipe'], env: rustEnv },
      );
      if (clippy.error)
        find('cargo clippy', 'not found on PATH or in ~/.cargo/bin; install it with rustup');
      else if (clippy.status)
        find(
          `cargo clippy -p ${crates.join(' -p ')} --all-targets -- -D warnings (in engine/rook)`,
          'fails:\n' + clippy.stderr.trim().split('\n').slice(0, 60).join('\n'),
        );
    }
  }
}

function message(body) {
  const text = body
    .split('\n')
    .filter((line) => !line.startsWith('#'))
    .join('\n');
  text.split('\n').forEach((line, i) => {
    checkMark(`message line ${i + 1}`, line);
  });
  if (
    /generated with|not (yet )?(built|compiled|tested)|^(co-authored-by|signed-off-by|claude-session):/im.test(
      text,
    )
  )
    find('message', 'remove trailers and stale build status');
  const trailers = execFileSync('git', ['interpret-trailers', '--parse'], {
    input: text,
    encoding: 'utf8',
  }).trim();
  if (trailers)
    find(
      'message',
      `ends in trailers; a message carries only the message, so remove:\n${trailers}`,
    );
}

const [mode, arg] = process.argv.slice(2);
if (mode === 'staged') changes();
else if (mode === 'message') message(readFileSync(arg, 'utf8'));
else if (mode === 'range' && arg) {
  changes(arg);
  for (const body of git('log', '-z', '--format=%B', arg + '..HEAD')
    .split('\0')
    .filter(Boolean))
    message(body);
} else throw new Error('rules.mjs staged | message <file> | range <base>');
if (findings.length) {
  console.error(
    `The commit breaks the repository's rules (scripts/hooks/rules.mjs):\n${findings.map((f) => '- ' + f).join('\n')}`,
  );
  process.exit(1);
}

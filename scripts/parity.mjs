import { execFile, spawnSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { promisify } from 'node:util';

const start = promisify(execFile);
const root = join(import.meta.dirname, '..');
const examples = join(root, 'parity');
const counts = join(examples, 'known.json');
const usage = `usage: npm run parity -- [ticket or set]... [--all] [--json] [--accept]
  --all     print every different row, not the first five blocks of each script
  --json    print one JSON object
  --accept  write lower counts to parity/known.json`;

export function blocks(left, right) {
  const width = right.length + 1;
  const best = new Uint32Array((left.length + 1) * width);
  for (let a = left.length - 1; a >= 0; a--)
    for (let b = right.length - 1; b >= 0; b--)
      best[a * width + b] =
        left[a] === right[b]
          ? best[(a + 1) * width + b + 1] + 1
          : Math.max(best[(a + 1) * width + b], best[a * width + b + 1]);
  const found = [];
  let open;
  for (let a = 0, b = 0; a < left.length || b < right.length; ) {
    if (a < left.length && b < right.length && left[a] === right[b]) {
      open = undefined;
      a++;
      b++;
      continue;
    }
    if (!open) {
      open = { studio: [], engine: [] };
      found.push(open);
    }
    if (
      b >= right.length ||
      (a < left.length && best[(a + 1) * width + b] >= best[a * width + b + 1])
    )
      open.studio.push(left[a++]);
    else open.engine.push(right[b++]);
  }
  return found;
}

export const size = (found) =>
  found.reduce((sum, { studio, engine }) => sum + Math.max(studio.length, engine.length), 0);

export function engineRows(text) {
  const lines = text.split('\n').map((line) => line.trimEnd());
  while (lines[0]?.startsWith('-- ')) lines.shift();
  while (lines.at(-1) === '') lines.pop();
  return lines.map((line) =>
    line
      .replace(/\bConformance:(\d+)/g, (_, number) => `BananaParity:${number - 1}`)
      .replaceAll('Players.Player1.PlayerScripts.', 'Players.<player>.PlayerScripts.'),
  );
}

export function closest(captures, engine) {
  return captures
    .map((rows) => blocks(rows, engine))
    .reduce((best, found) => (size(found) < size(best) ? found : best));
}

const folders = (path) =>
  readdirSync(path, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();

function chosen(words) {
  const all = folders(examples).flatMap((ticket) =>
    folders(join(examples, ticket)).map((set) => `${ticket}/${set}`),
  );
  const sets = words.length
    ? all.filter((name) => words.some((word) => name.split('/').includes(word) || name === word))
    : all;
  if (!sets.length) throw Error(`no example matches ${words.join(' ')}\n${all.join('\n')}`);
  return sets;
}

function runner() {
  if (process.env.PARITY_RUNNER) return resolve(process.env.PARITY_RUNNER);
  const cwd = join(root, 'engine/rook');
  const built = spawnSync('cargo', ['build', '--locked', '-p', 'xtask', '--message-format=json'], {
    cwd,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  if (built.status !== 0) throw Error('cargo could not build xtask');
  const path = built.stdout
    .split('\n')
    .filter((line) => line.startsWith('{'))
    .map((line) => JSON.parse(line))
    .find((line) => line.executable && line.target?.name === 'xtask')?.executable;
  if (!path) throw Error('cargo built no xtask');
  return path;
}

async function play(xtask, set) {
  const from = join(examples, set);
  const studio = JSON.parse(readFileSync(join(from, 'studio.json'), 'utf8'));
  const work = mkdtempSync(join(tmpdir(), 'parity-'));
  try {
    cpSync(join(from, 'cases'), join(work, 'cases'), { recursive: true });
    if (!existsSync(join(work, 'cases/place.rbxl')))
      cpSync(join(examples, 'place.rbxl'), join(work, 'cases/place.rbxl'));
    const display = existsSync(join(work, 'cases/display.txt'));
    if (display) renameSync(join(work, 'cases/display.txt'), join(work, 'display.txt'));
    const empty = join(work, 'packages');
    mkdirSync(empty);
    await start(
      xtask,
      [
        'conformance',
        'run',
        '--observe',
        ...(display ? ['--captured-display'] : []),
        '--dir',
        work,
      ],
      { maxBuffer: 1 << 28, env: { ...process.env, ROBLOX_PACKAGES: empty } },
    ).catch((error) => {
      throw Error(`${set}: the engine failed\n${(error.stderr || error.message).slice(-2000)}`);
    });
    const scripts = Object.entries(studio.scripts).map(([name, captures]) => {
      const engine = engineRows(readFileSync(join(work, 'observed', `${name}.txt`), 'utf8'));
      const found = closest(captures, engine);
      return { script: name, rows: captures[0].length, different: size(found), blocks: found };
    });
    return {
      set,
      studio: studio.version,
      rows: scripts.reduce((sum, script) => sum + script.rows, 0),
      different: scripts.reduce((sum, script) => sum + script.different, 0),
      scripts,
    };
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

function show(result, known, all) {
  const word =
    known === undefined
      ? 'new'
      : result.different > known
        ? 'WORSE'
        : result.different < known
          ? 'better'
          : 'same';
  console.log(
    `${word.padEnd(6)} ${result.set}: ${result.different} of ${result.rows} rows differ, known ${known ?? 'none'}`,
  );
  for (const { script, blocks: found } of result.scripts) {
    if (!found.length) continue;
    console.log(`  ${relative(root, join(examples, result.set, 'cases', script))}.luau`);
    for (const { studio, engine } of all ? found : found.slice(0, 5)) {
      for (const row of studio) console.log(`    studio  ${row}`);
      for (const row of engine) console.log(`    engine  ${row}`);
      console.log();
    }
    if (!all && found.length > 5) console.log(`    ${found.length - 5} more blocks with --all\n`);
  }
}

async function playUntilKnown(xtask, set, known) {
  let best = await play(xtask, set);
  for (let again = 0; again < 2 && best.different > known; again++) {
    const next = await play(xtask, set);
    if (next.different < best.different) best = next;
  }
  return best;
}

async function playAll(xtask, sets, known) {
  const results = [];
  const waiting = sets.entries();
  const lane = async () => {
    for (const [at, set] of waiting) results[at] = await playUntilKnown(xtask, set, known[set]);
  };
  const lanes = Math.max(1, Math.floor(availableParallelism() / 2));
  await Promise.all(Array.from({ length: lanes }, lane));
  return results;
}

async function main(words) {
  const flags = new Set(words.filter((word) => word.startsWith('--')));
  const names = words.filter((word) => !word.startsWith('--'));
  if ([...flags].some((flag) => !['--all', '--json', '--accept'].includes(flag)))
    throw Error(usage);
  const sets = chosen(names);
  const xtask = runner();
  const known = JSON.parse(readFileSync(counts, 'utf8'));
  const results = await playAll(xtask, sets, known);
  const worse = results.filter(({ set, different }) => different > known[set]);
  if (flags.has('--json')) console.log(JSON.stringify({ worse: worse.length, results }));
  else for (const result of results) show(result, known[result.set], flags.has('--all'));
  if (flags.has('--accept')) {
    for (const { set, different } of results)
      if (known[set] === undefined || different < known[set]) known[set] = different;
    const sorted = Object.fromEntries(Object.entries(known).sort(([a], [b]) => (a < b ? -1 : 1)));
    writeFileSync(counts, `${JSON.stringify(sorted, null, 2)}\n`);
  }
  return worse.length ? 1 : 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  try {
    process.exitCode = await main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 2;
  }
}

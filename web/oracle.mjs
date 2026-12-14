// One question put to two engines, to learn where the tab's engine differs from Roblox's.
// The question is a probe: a Luau chunk that returns a list of strings and never waits (census.luau is one).
// Roblox answers it in a Luau task (opencloud.mjs `run`): the place is loaded and stands still, its own scripts
// don't start and physics doesn't run. The tab answers it the same way: the page's `oracle` loads the place
// without starting it and runs the probe there (worker.js, `still` and `ask` in browser.rs).
// Both are given the same place file, so every line only one of them says is a difference between the engines.
import { spawn } from 'node:child_process';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const lab = fileURLToPath(new URL('.', import.meta.url));

/**
 * What the probe (a Luau file) says in the tab's engine about a place file: `{lines, warnings, errors, ms}`.
 * `errors` is why the probe stopped, when it did; `ms` is how long it ran.
 * The tab's server is started without this machine's Open Cloud key: it has nothing to ask Roblox here.
 */
export async function inTab({ place, probe, timeoutMs = 120000 }) {
  const { ROBLOX_OPEN_CLOUD_API_KEY: _, ...env } = process.env;
  const server = spawn(process.execPath, ['run.mjs', 'oracle'], {
    cwd: lab,
    env: {
      ...env,
      WORLD: resolve(place),
      PROBE: resolve(probe),
      PORT: '0',
      TIMEOUT: String(timeoutMs),
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let out = '',
    complaints = '';
  server.stdout.on('data', (text) => (out += text));
  server.stderr.on('data', (text) => (complaints += text));
  const code = await new Promise((done, failed) => {
    server.once('error', failed);
    server.once('close', done);
  });
  // The server's first line is its address. The page's report, as JSON, is the rest.
  let report;
  try {
    report = JSON.parse(out.slice(out.indexOf('\n') + 1));
  } catch {
    throw Error(
      `The tab gave no report (run.mjs ended with ${code}${code === 2 ? ': it took too long' : ''}). ${complaints
        .split('\n')
        .filter((line) => /error/i.test(line))
        .slice(-3)
        .join(' ')}`.trim(),
    );
  }
  if (report.failure) throw Error('The tab failed: ' + report.failure);
  return report.oracle;
}

/**
 * Two lists of lines held against each other, each line counted as often as it is said:
 * `{same, onlyFirst, onlySecond, agreement}`. `agreement` is the share of all lines said that both say,
 * 1 when the lists hold the same lines.
 */
export function differ(first, second) {
  const left = new Map();
  for (const line of second) left.set(line, (left.get(line) || 0) + 1);
  const onlyFirst = [];
  let same = 0;
  for (const line of first) {
    const times = left.get(line);
    if (times) {
      left.set(line, times - 1);
      same++;
    } else onlyFirst.push(line);
  }
  const onlySecond = [];
  for (const [line, times] of left) for (let i = 0; i < times; i++) onlySecond.push(line);
  const said = first.length + second.length - same;
  return {
    same,
    onlyFirst: onlyFirst.sort(),
    onlySecond: onlySecond.sort(),
    agreement: said ? same / said : 1,
  };
}

// Keep the same host reservation as browser replays through the Metal fence.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { promisify } from 'node:util';
import { monitor, quiet } from './host.mjs';

const [fixture, label, mode = 'native'] = process.argv.slice(2);
for (const name of [fixture, label])
  assert(name && /^[a-z0-9_-]+$/.test(name), 'metal-run.mjs <fixture> <report> [native|sets]');
assert(['native', 'sets'].includes(mode));
const binary = resolve(import.meta.dirname, '../host/target/release/examples/metal');
const root = resolve(import.meta.dirname, '../../out/render-lab');
const output = resolve(root, label + '.json');
const shots = resolve(root, label + '-shots');
assert(!existsSync(output) && !existsSync(shots), 'choose a fresh report name');
assert(existsSync(binary), 'build the release metal example first');
const fingerprint = () => createHash('sha256').update(readFileSync(binary)).digest('hex');

await quiet();
const before = fingerprint();
let competing = false;
const watch = setInterval(() => {
  competing ||= monitor(process.pid).competing;
}, 500);
try {
  const { stdout } = await promisify(execFile)(binary, [resolve(root, fixture), mode], {
    env: { ...process.env, METAL_SHOTS: shots },
  });
  const run = JSON.parse(stdout);
  assert.equal(before, fingerprint(), 'Metal binary changed during replay');
  assert.equal(run.mode, mode);
  assert.equal(run.rows.length, 69);
  writeFileSync(output, JSON.stringify({ ...run, binary: before, competing }), { flag: 'wx' });
  assert(!competing, 'competing browser during native replay');
  console.log(output);
} finally {
  clearInterval(watch);
}

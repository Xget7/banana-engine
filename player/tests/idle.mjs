// Force the rare idle variant to catch snapping between sparse limb keys.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const output = execFileSync(process.execPath, ['run.mjs', 'play-paced-pose'], {
  cwd: fileURLToPath(new URL('../../web/', import.meta.url)),
  encoding: 'utf8',
  stdio: ['ignore', 'pipe', 'inherit'],
  maxBuffer: 16 * 1024 * 1024,
  env: { ...process.env, ADDON: '../player', TIMEOUT: '150000' },
  timeout: 160000,
});
const result = JSON.parse(output.slice(output.indexOf('{')));
const lines = result.said.filter((line) => line.includes('POSE'));
console.log(lines);
assert(!result.failure, result.failure);
assert(
  lines.some((line) => line.endsWith('POSE client ok true')),
  'Idle variant must keep limbs smooth',
);

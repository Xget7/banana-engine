// Record only fingerprints. A turn must not reformat another turn's existing edits.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, lstatSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { files, git } from './files.mjs';

process.chdir(resolve(import.meta.dirname, '../..'));
const { session_id, hook_event_name, stop_hook_active } = JSON.parse(readFileSync(0, 'utf8'));
const hash = (data) => createHash('sha256').update(data).digest('hex');
const snapshot = git('rev-parse', '--git-path', 'quality-' + hash(session_id)).trim();
// A snapshot cannot attribute a write to a particular session. Mark both
// turns on overlap, including the one that will finish last or retry.
const shared = snapshot + '.shared';
function markOverlap() {
  const dir = dirname(snapshot);
  for (const name of readdirSync(dir)) {
    if (!/^quality-[a-f0-9]{64}$/.test(name) || name === basename(snapshot)) continue;
    writeFileSync(join(dir, name + '.shared'), '', { mode: 0o600 });
    writeFileSync(shared, '', { mode: 0o600 });
  }
}

function fingerprints() {
  return Object.fromEntries(
    files()
      .filter((p) => lstatSync(p, { throwIfNoEntry: false })?.isFile())
      .map((p) => [p, hash(readFileSync(p))]),
  );
}
if (hook_event_name === 'UserPromptSubmit') {
  rmSync(shared, { force: true });
  writeFileSync(snapshot, JSON.stringify({ before: fingerprints() }), { mode: 0o600 });
  markOverlap();
} else if (hook_event_name === 'Stop' && existsSync(snapshot)) {
  const { before, retried } = JSON.parse(readFileSync(snapshot, 'utf8'));
  const now = fingerprints();
  const changed = Object.keys(now).filter((p) => now[p] !== before[p]);
  const deleted = Object.keys(before).some((p) => !(p in now));
  if (changed.length || deleted) {
    const mode = existsSync(shared) ? 'verify' : 'turn';
    const result = spawnSync(process.execPath, ['scripts/quality/run.mjs', mode, ...changed], {
      encoding: 'utf8',
      maxBuffer: 4 * 1024 * 1024,
    });
    if (result.status !== 0) {
      const reason = (
        (mode === 'verify'
          ? 'Concurrent sessions detected. Check only your own changes. No automatic fixes applied.\n'
          : 'Fix the engine checks before finishing.\n') +
        (result.error || result.stdout + result.stderr)
      ).slice(0, 6000);
      if (!stop_hook_active && !retried) {
        writeFileSync(snapshot, JSON.stringify({ before, retried: true }));
        console.log(JSON.stringify({ decision: 'block', reason }));
        process.exit(0);
      }
      console.error(reason);
      process.exitCode = 1;
    }
  }
  rmSync(snapshot, { force: true });
  rmSync(shared, { force: true });
}

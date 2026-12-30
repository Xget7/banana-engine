import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

function folder(t) {
  const cwd = mkdtempSync(join(tmpdir(), 'banana-engine-batch-'));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  cpSync('scripts/batch', join(cwd, 'batch'), { recursive: true });
  mkdirSync(join(cwd, 'bin'));
  return cwd;
}

test('a stage that fails ends the batch while another one is still running', (t) => {
  const cwd = folder(t);
  const command = (name, text) =>
    writeFileSync(join(cwd, name), `#!/bin/bash\n${text}\n`, { mode: 0o755 });
  for (const name of ['git', 'curl']) command(`bin/${name}`, 'exit 0');
  command('bin/ssh', 'case "$*" in *batch.sh*) exec sleep 60 ;; esac');
  command('batch/page.sh', '[ "$1" = ready ] || { echo "talk FAIL"; exit 1; }');
  command('batch/ship.sh', 'touch "$WORK/shipped"');
  writeFileSync(join(cwd, 'record.md'), '- Batch 7\n');
  const result = spawnSync(
    'python3',
    ['batch/land.py', '7', 'record.md', '--sets', 'solid', 'HEAD'],
    {
      cwd,
      encoding: 'utf8',
      timeout: 30000,
      env: {
        ...process.env,
        PATH: `${join(cwd, 'bin')}:${process.env.PATH}`,
        BANANA_RUNNER: 'runner',
        BANANA_ENGINE: cwd,
        CHECKOUT: cwd,
        WORK: cwd,
      },
    },
  );
  assert.equal(result.status, 1, result.stdout + result.stderr);
  assert.match(result.stdout, /STOPPED at page[\s\S]*talk FAIL/);
  assert.doesNotMatch(result.stdout, /ship/);
});

test('a command that says nothing is ended at its limit', (t) => {
  const cwd = folder(t);
  const result = spawnSync('python3', ['batch/guard.py', '1', '20', 'log', 'sleep', '60'], {
    cwd,
    encoding: 'utf8',
    timeout: 30000,
  });
  assert.equal(result.status, 124, result.stdout + result.stderr);
  assert.match(result.stdout, /silent for 1 s/);
});

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { closeSync, mkdtempSync, openSync, rmdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { tryReserve } from './host.mjs';

test('a competing benchmark waits between tabs and can recover after a crash', {
  timeout: 10000,
}, async (t) => {
  const path = mkdtempSync(join(tmpdir(), 'render-reservation-'));
  const fd = openSync(path, 'r');
  const code = `
    import { openSync } from 'node:fs';
    import { tryReserve } from '${new URL('./host.mjs', import.meta.url).href}';
    const fd = openSync(process.argv[1], 'r');
    process.send(tryReserve(fd));
    process.stdin.resume();
  `;
  const owner = spawn(process.execPath, ['--input-type=module', '-e', code, path], {
    stdio: ['pipe', 'ignore', 'inherit', 'ipc'],
  });
  t.after(() => {
    if (!owner.killed) owner.kill();
    closeSync(fd);
    rmdirSync(path);
  });
  const [acquired] = await once(owner, 'message');
  assert.equal(acquired, true);
  assert.equal(tryReserve(fd), false);
  const stopped = once(owner, 'exit');
  owner.kill('SIGKILL');
  await stopped;
  assert.equal(tryReserve(fd), true);
});

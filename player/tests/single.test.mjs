import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const web = fileURLToPath(new URL('../../web/', import.meta.url));

async function freePort() {
  const probe = createServer().listen(0, '127.0.0.1');
  await once(probe, 'listening');
  const { port } = probe.address();
  probe.close();
  return port;
}

function setup(t) {
  const folder = mkdtempSync(join(tmpdir(), 'banana-single-'));
  const record = join(folder, 'editor.json');
  const children = [];
  t.after(async () => {
    for (const child of children) if (child.exitCode === null) child.kill('SIGKILL');
    rmSync(folder, { recursive: true, force: true });
  });
  async function open(port) {
    const child = spawn(process.execPath, ['run.mjs', 'play', '--serve'], {
      cwd: web,
      env: {
        ...process.env,
        ADDON: '../player',
        CITY_CONTROL: '',
        EDITOR_RECORD: record,
        PORT: String(port),
        WORLD: join(web, 'baseplate.rbxlx'),
      },
      stdio: ['ignore', 'pipe', 'inherit'],
    });
    children.push(child);
    let said = '';
    while (!said.includes('http://127.0.0.1:' + (port || '')))
      said += (await once(child.stdout, 'data'))[0];
    return { child, said, origin: said.match(/http:\/\/127\.0\.0\.1:\d+\n$/)?.[0].trim() };
  }
  return { open, record };
}

test('opening the editor again replaces the one that is running', { timeout: 30000 }, async (t) => {
  const { open, record } = setup(t);
  const [first, second] = [await freePort(), await freePort()];
  const old = await open(first);
  const gone = once(old.child, 'exit');
  const current = await open(second);
  await gone;
  await assert.rejects(fetch(old.origin + '/addon'));
  assert.equal((await fetch(current.origin + '/addon')).status, 200);
  assert.equal(JSON.parse(readFileSync(record, 'utf8')).pid, current.child.pid);

  const replaced = once(current.child, 'exit');
  const same = await open(second);
  await replaced;
  assert.equal((await fetch(same.origin + '/addon')).status, 200);

  const closed = once(same.child, 'exit');
  same.child.kill();
  await closed;
  assert.equal(existsSync(record), false);
});

test('a test server on any free port leaves the editor alone', { timeout: 30000 }, async (t) => {
  const { open, record } = setup(t);
  const editor = await open(await freePort());
  const saved = readFileSync(record, 'utf8');
  await open(0);
  assert.equal((await fetch(editor.origin + '/addon')).status, 200);
  assert.equal(readFileSync(record, 'utf8'), saved);
});

test('a stale record never stops a process that is not the editor', {
  timeout: 30000,
}, async (t) => {
  const { open, record } = setup(t);
  const other = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)']);
  t.after(() => other.kill('SIGKILL'));
  await once(other, 'spawn');
  writeFileSync(record, JSON.stringify({ pid: other.pid, started: 'Thu Jan  1 00:00:00 1970' }));
  await open(await freePort());
  assert.equal(other.exitCode, null);
  assert.equal(other.signalCode, null);
});

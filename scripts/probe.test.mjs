import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';

const probe = resolve(process.env.BANANA_ENGINE_PROBE || 'engine/probe.mjs');
const place = readFileSync(new URL('../web/baseplate.rbxlx', import.meta.url));
const server = `assert(game:GetService("RunService"):IsServer())
assert(workspace.Baseplate.Anchored)
return true`;
const client = `assert(game:GetService("RunService"):IsClient())
assert(workspace.Baseplate.Size.X == 512)
return true`;

function run(t, version, check) {
  const dir = mkdtempSync(join(tmpdir(), 'banana-engine-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const args = [probe, version, 'server.luau'];
  writeFileSync(join(dir, 'server.luau'), server);
  if (check) {
    writeFileSync(join(dir, 'client.luau'), check);
    args.push('client.luau');
  }
  const result = spawnSync(process.execPath, args, {
    input: place,
    cwd: dir,
    env: {},
    encoding: 'utf8',
    timeout: 30000,
    killSignal: 'SIGKILL',
  });
  assert.ifError(result.error);
  return result;
}

test('a baseplate is readable on both sides of a disposable simulation', (t) => {
  for (const script of [undefined, client]) {
    const out = run(t, 'banana-probe-v1', script);
    assert.equal(out.status, 0, out.stderr);
    assert.equal(
      out.stdout.trimEnd().split('\n').at(-1),
      'banana-probe-v1 behavior=passed steps=180 server=passed' + (script ? ' client=passed' : ''),
    );
  }
});

test('a failed client assertion or unknown protocol cannot produce approval', (t) => {
  for (const [version, script, reason] of [
    ['banana-probe-v1', 'error("client condition failed")', /client condition failed/],
    ['banana-probe-v2', client, /expected banana-probe-v1/],
  ]) {
    const out = run(t, version, script);
    assert.equal(out.status, 1);
    assert.doesNotMatch(out.stdout, /behavior=passed/);
    assert.match(out.stderr, reason);
  }
});

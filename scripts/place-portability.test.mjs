import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import test from 'node:test';

const probe = resolve(process.env.BANANA_ENGINE_PROBE || 'engine/probe.mjs');
for (const [name, check] of [
  ['synthetic', 'place-portability'],
  ['unknown', 'place-future'],
]) {
  for (const ext of ['rbxl', 'rbxlx']) {
    const file = `${name}.${ext}`;
    test(`server and client load ${file}`, () => {
      const script = resolve(`scripts/fixtures/${check}.luau`);
      const result = spawnSync(process.execPath, [probe, 'banana-probe-v1', script, script], {
        input: readFileSync(resolve('out/be011', file)),
        encoding: 'utf8',
        env: {},
        timeout: 30000,
        killSignal: 'SIGKILL',
      });
      assert.ifError(result.error);
      assert.equal(result.status, 0, result.stderr);
      assert.match(result.stdout, /behavior=passed steps=180 server=passed client=passed/);
    });
  }
}

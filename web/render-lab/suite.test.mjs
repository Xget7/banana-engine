// Real check.mjs regressions, without starting Chrome. The car path is absent
// only in this copy. The relay tests supply their own local upstream.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import test from 'node:test';
import { verdict } from './verdict.mjs';

test('JOBS keeps missing car and broken offline miss accounting visible', (t) => {
  const dir = mkdtempSync(resolve(tmpdir(), 'lab-cases-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const cwd = resolve(dir, 'web');
  for (const file of [
    'check.mjs',
    'chrome.mjs',
    'tab.mjs',
    'tests/record.mjs',
    'tests/relay.test.mjs',
    'asset-loader',
    'server',
  ])
    cpSync(new URL('../' + file, import.meta.url), resolve(cwd, file), { recursive: true });
  const { ROBLOX_OPEN_CLOUD_API_KEY: _, ...env } = process.env;
  const relay = resolve(cwd, 'server/relay.mjs');
  for (const broken of [false, true]) {
    if (broken) {
      const text = readFileSync(relay, 'utf8');
      assert(text.includes('stats.replayMiss++;'));
      writeFileSync(relay, text.replace('stats.replayMiss++;', ''));
    }
    for (const jobs of ['1', '4']) {
      const run = spawnSync(process.execPath, ['check.mjs', 'drive', 'model', 'relay'], {
        cwd,
        encoding: 'utf8',
        env: { ...env, CAR: resolve(dir, 'absent.rbxl'), JOBS: jobs },
      });
      assert.equal(run.status, broken ? 1 : 0, run.stdout + run.stderr);
      const result = verdict('correct', run);
      assert(!result.passed);
      assert.deepEqual(result.cases, {
        drive: 'SKIP',
        model: 'SKIP',
        relay: broken ? 'FAIL' : 'PASS',
      });
    }
  }
});

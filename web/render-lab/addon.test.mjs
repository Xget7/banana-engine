// An isolated editor contract keeps this regression runnable from a clean checkout.
import assert from 'node:assert/strict';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { pathToFileURL } from 'node:url';

test('capture serves only declared game scripts and replay needs no editor', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'lab-addon-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const env = { CAPTURE: process.env.CAPTURE, CITY: process.env.CITY };
  t.after(() => {
    for (const [key, value] of Object.entries(env))
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
  });
  const lab = join(dir, 'web/render-lab/addon.mjs');
  cpSync(new URL('addon.mjs', import.meta.url), lab);
  cpSync(new URL('../server/addon.mjs', import.meta.url), join(dir, 'web/server/addon.mjs'));
  const { default: make } = await import(pathToFileURL(lab));
  process.env.CITY = '1';
  process.env.CAPTURE = '0';
  const replay = await make({});
  assert.equal(replay.route({}, {}, { path: 'start.luau' }), false);
  process.env.CAPTURE = '1';
  await assert.rejects(make({}), { code: 'ERR_MODULE_NOT_FOUND' });
  const player = join(dir, 'player');
  mkdirSync(player);
  writeFileSync(
    join(player, 'addon.mjs'),
    "export default () => ({client:['start.luau'],server:['absent.luau'],files:['note.txt'],events:['Start']})",
  );
  writeFileSync(join(player, 'start.luau'), 'return 1');
  writeFileSync(join(player, 'note.txt'), 'editor only');
  const capture = await make({});
  assert.deepEqual(capture.events, ['Start']);
  assert.deepEqual(capture.client, ['start.luau']);
  assert.deepEqual(capture.server, ['absent.luau']);
  let status = 200,
    body;
  const res = {
    end(data) {
      body = data;
    },
    writeHead(code) {
      status = code;
      return this;
    },
  };
  assert.equal(capture.route({}, res, { path: 'start.luau' }), true);
  assert.equal(body.toString(), 'return 1');
  assert.equal(capture.route({}, res, { path: 'note.txt' }), false);
  assert.equal(capture.route({}, res, { path: 'absent.luau' }), true);
  assert.equal(status, 404);
  capture.close();
});

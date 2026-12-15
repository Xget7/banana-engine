// One sealed renderer and one GPU reservation per process.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { openTab, rgba } from '../../tab.mjs';
import { monitor, quiet } from '../host.mjs';

const [name, trial = 'sample'] = process.argv.slice(2);
assert([name, trial].every((v) => v && /^[a-z0-9_-]+$/.test(v)));
const root = resolve('../out/render-lab');
const build = resolve(root, 'spatial-' + name);
const draw = resolve(build, 'draw');
const tape = resolve(root, 'bananaengine-raw');
const mode = readFileSync(resolve(build, 'mode'), 'utf8').trim();
assert.match(mode, /^(native|control|edge|coverage) replay$/);
const native = mode.startsWith('native ');
const digest = (...data) => data.reduce((h, b) => h.update(b), createHash('sha256')).digest('hex');
const hash = () =>
  digest(...['draw.js', 'draw_bg.wasm'].map((file) => readFileSync(resolve(draw, file))));
const binary = hash();
assert.equal(binary, readFileSync(resolve(draw, 'replay.sha256'), 'utf8'));
const out = resolve(build, trial);
mkdirSync(out);
await quiet();
const tab = await openTab({
  pagePath: 'bench',
  query: 'full',
  focused: true,
  early: ['window.packetWidth=4', ...(native ? [] : ['window.halfScene=true'])],
  env: {
    ADDON: './render-lab',
    DRAW: draw,
    TAPE: tape,
    CAPTURE: '0',
    RELAY_REPLAY: '1',
    WORLD_PACKS: '',
  },
});
let competing = false;
const sample = () => {
  competing ||= monitor(tab.chromePid).competing;
};
const timer = setInterval(sample, 500);
try {
  await tab.until('!!window.result', 'spatial replay', 240000);
  const r = await tab.read('window.result');
  if (r.error) throw Error(r.error + ' ' + r.stack);
  assert.equal(r.tape, digest(readFileSync(resolve(tape, 'manifest.json'))));
  assert.equal(r.reads, 0);
  assert.deepEqual(
    r.checkpoints.map((c) => c.index),
    [0, 35, 71],
  );
  for (const [i, c] of r.checkpoints.entries()) {
    assert.equal(+c.renderScale, native ? 1 : 0.5);
    assert.equal(c.sceneSize, native ? '1280x812' : '640x406');
    assert.equal(+c.samples, 4);
    assert.equal(+c.lodScale, 1);
    const data = Buffer.from(
      await tab.read('shots[' + i + '].toDataURL().split(",")[1]'),
      'base64',
    );
    assert.equal(digest(rgba(data)), c.rgba);
    writeFileSync(resolve(out, c.index + '.png'), data);
  }
  sample();
  assert(!competing, 'competing browser');
  assert.deepEqual(tab.complaints, []);
  assert.equal(binary, hash());
  writeFileSync(
    resolve(out, 'report.json'),
    JSON.stringify(
      { ...r, binary, mode, revision: readFileSync(resolve(build, 'revision'), 'utf8').trim() },
      null,
      2,
    ) + '\n',
  );
  console.log(out, r.gpuMs, r.wall.p50, r.wall.p95);
} finally {
  clearInterval(timer);
  await tab.close();
}

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { bundleEditor } from '../server/editor.mjs';

const origin = 'http://127.0.0.1:' + (process.env.PORT || 4173) + '/';
const inspect = (body) =>
  fetch(origin + 'model-inspect', {
    method: 'POST',
    headers: { 'content-type': 'application/octet-stream' },
    body,
  });
const relay = (url) => fetch(origin + 'relay', { method: 'POST', headers: { 'x-relay-url': url } });
test('served files match the installed build', async () => {
  assert.equal(await (await fetch(origin + 'planner.js')).text(), await bundleEditor());
  for (const path of ['robots.png', 'first-game.png']) {
    const response = await fetch(origin + path);
    assert.equal(response.status, 200);
    assert.deepEqual(
      Buffer.from(await response.arrayBuffer()),
      readFileSync(new URL('../' + path, import.meta.url)),
    );
  }
  for (const path of [
    'models.js',
    'models.luau',
    'items.js',
    'city.js',
    'city.css',
    'design.css',
    'planner.css',
    'interview.css',
    'banana.svg',
    'arrival.luau',
    'point.luau',
    'spawn.luau',
    'planner.luau',
    'feedback.js',
    'ticket-model.js',
    'quests/types.js',
    'quests/config.js',
    'quests/repo.js',
    'quests/service.js',
    'tickets.js',
    'tickets.css',
  ]) {
    assert.equal(
      await (await fetch(origin + path)).text(),
      readFileSync(new URL('../' + path, import.meta.url), 'utf8'),
    );
  }
});
test('visuals serve only rendered media with seekable clips', async () => {
  const paths = await (await fetch(origin + 'visuals')).json();
  if (process.env.CHECK_VISUALS === '1') assert.equal(paths.length, 20);
  assert.equal((await fetch(origin + 'visuals/not-a-preview.webm')).status, 404);
  for (const path of paths) {
    assert.match(path, /^visuals\/[a-z]+\.web[mp]$/);
    const expected = readFileSync(new URL('../../out/' + path, import.meta.url));
    const head = await fetch(origin + path, { method: 'HEAD' });
    assert.equal(
      head.headers.get('content-type'),
      path.endsWith('webm') ? 'video/webm' : 'image/webp',
    );
    assert.equal(Number(head.headers.get('content-length')), expected.length);
    const seek = await fetch(origin + path, { headers: { Range: 'bytes=4-31' } });
    assert.equal(seek.status, 206);
    assert.equal(seek.headers.get('content-range'), 'bytes 4-31/' + expected.length);
    assert.deepEqual(Buffer.from(await seek.arrayBuffer()), expected.subarray(4, 32));
    const invalid = await fetch(origin + path, {
      headers: { Range: 'bytes=' + expected.length + '-' },
    });
    assert.equal(invalid.status, 416);
  }
});
test('shared player and quest route', async () => {
  for (const path of ['worker.js', 'play.js', 'index.html']) {
    assert.equal(
      await (await fetch(origin + path)).text(),
      readFileSync(new URL('../../web/' + path, import.meta.url), 'utf8'),
    );
  }
  assert.equal(
    await (await fetch(origin + 'tickets')).text(),
    readFileSync(new URL('../tickets.html', import.meta.url), 'utf8'),
  );
});
test('invalid files fail without disrupting further inspections', async () => {
  for (const body of [
    'wrong',
    '<roblox version="4"></roblox>',
    '<roblox version="4"><Item class="Workspace" referent="W"/></roblox>',
  ]) {
    assert.equal((await inspect(body)).status, 422);
  }
});
test('missing references and unknown classes are reported', async () => {
  const r = await inspect(
    '<roblox version="4"><Item class="FutureClass" referent="a"><Properties><Ref name="Target">missing</Ref></Properties></Item></roblox>',
  );
  const result = await r.json();
  assert.equal(result.missingReferences, 1);
  assert.deepEqual(result.unknownClasses, ['FutureClass']);
});
test('load source bytes without any changes', async () => {
  const bytes = readFileSync(new URL('model-test.rbxmx', import.meta.url));
  const r = await (await inspect(bytes)).json();
  assert.equal(r.references, 2);
  assert.equal(r.scripts, 2);
  assert.equal(r.count, 10);
  const location = (
    await (await relay('https://assetdelivery.roblox.com/v2/assetId/' + r.id)).json()
  ).locations[0].location;
  assert.deepEqual(Buffer.from(await (await relay(location)).arrayBuffer()), bytes);
});
test('distinguishes recognized but inactive constraints from implemented ones', async () => {
  const names = [
    'UniversalConstraint',
    'PlaneConstraint',
    'RigidConstraint',
    'LineForce',
    'TorsionSpringConstraint',
    'AnimationConstraint',
  ];
  const nodes = [...names, 'PrismaticConstraint', 'CylindricalConstraint', 'AlignPosition'].map(
    (c, i) => '<Item class="' + c + '" referent="R' + i + '"><Properties/></Item>',
  );
  const r = await (await inspect('<roblox version="4">' + nodes.join('') + '</roblox>')).json();
  assert.deepEqual(r.inactiveConstraints, names);
  assert.equal(r.count, nodes.length);
});

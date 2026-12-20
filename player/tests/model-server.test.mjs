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
  for (const path of ['robots.png', 'free-camera.png']) {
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

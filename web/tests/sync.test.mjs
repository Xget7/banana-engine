// What the lab server does for the tab's sync with Roblox, with Roblox played by a stand-in: `node --test tests/sync.test.mjs`.

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { responses } from '../server/responses.mjs';
import { sync } from '../server/sync.mjs';
import { scopes, standIn } from './roblox-standin.mjs';

const place = Buffer.from('<roblox version="4"><Item class="Workspace"/></roblox>');
const edited = Buffer.from(
  '<roblox version="4"><Item class="Workspace"/><Item class="Lighting"/></roblox>',
);
const names = ['ROBLOX_OPEN_CLOUD_API_KEY', 'ROBLOX_PLACE_ID', 'ROBLOX_UNIVERSE_ID'];
// A Roblox with places 777 and 888, and a server whose environment is `env`.
function setup(env = {}) {
  for (const name of names) delete process.env[name];
  Object.assign(process.env, env);
  const roblox = standIn({
    places: { 777: { universe: 55, bytes: place }, 888: { universe: 55, bytes: place } },
  });
  globalThis.fetch = roblox.fetch;
  return roblox;
}
const keyed = { ROBLOX_OPEN_CLOUD_API_KEY: 'test-key', ROBLOX_PLACE_ID: '777' };
// One request as the tab sends it; what it gets back.
async function ask(method, path, body = Buffer.alloc(0)) {
  const out = {};
  const res = {
    writeHead(status, headers) {
      out.status = status;
      out.headers = headers;
      return this;
    },
    end(data) {
      out.body = data;
      out.done = true;
    },
  };
  await sync({ method }, responses(res), new URL(path, 'http://127.0.0.1'), body, {
    wait: async () => {},
  });
  assert(out.done, 'the server answered');
  if (String(out.headers['content-type']).includes('json')) out.json = JSON.parse(out.body);
  return out;
}

test('the page learns what this server can do, and nothing of the key', async () => {
  setup();
  assert.deepEqual((await ask('GET', '/sync')).json, { key: false, save: false });
  setup({ ROBLOX_OPEN_CLOUD_API_KEY: 'test-key' });
  assert.deepEqual((await ask('GET', '/sync')).json, { key: true, save: false });
  setup(keyed);
  const told = await ask('GET', '/sync');
  assert.deepEqual(told.json, { key: true, save: true, placeId: '777' });
  assert(!String(told.body).includes('test-key'));
});

test("a place is pulled from Roblox by its id, with the server's key", async () => {
  const roblox = setup(keyed);
  const got = await ask('GET', '/sync/place?id=888');
  assert.equal(got.status, 200);
  assert.deepEqual(Buffer.from(got.body), place);
  assert.equal(roblox.asked[0].url, 'https://apis.roblox.com/asset-delivery-api/v1/assetId/888');
  // Without an id, the place this server saves to.
  await ask('GET', '/sync/place');
  assert.equal(
    roblox.asked.at(-2).url,
    'https://apis.roblox.com/asset-delivery-api/v1/assetId/777',
  );
  assert.equal((await ask('GET', '/sync/place?id=7x7')).status, 400);
});

test('without a key nothing is asked of Roblox, and the page is told why', async () => {
  const roblox = setup();
  const got = await ask('GET', '/sync/place?id=777');
  assert.equal(got.status, 503);
  assert.match(got.json.error, /ROBLOX_OPEN_CLOUD_API_KEY/);
  assert.equal((await ask('POST', '/sync/save', place)).status, 503);
  assert.equal(roblox.asked.length, 0);
});

test('a save goes to the place this server names, never to one the page names', async () => {
  const roblox = setup(keyed);
  const saved = await ask('POST', '/sync/save?placeId=888&id=888', edited);
  assert.deepEqual(saved.json, { version: 2, published: false, placeId: '777' });
  assert.deepEqual(roblox.places.get('777').versions.at(-1), { bytes: edited, published: false });
  assert.equal(roblox.places.get('888').versions.length, 1, 'the page chose the place');
  // Published only when the page says so.
  assert.deepEqual((await ask('POST', '/sync/save?publish=1', edited)).json, {
    version: 3,
    published: true,
    placeId: '777',
  });
  // A server with a key and no place to save to saves nothing.
  const other = setup({ ROBLOX_OPEN_CLOUD_API_KEY: 'test-key' });
  const refused = await ask('POST', '/sync/save', edited);
  assert.equal(refused.status, 503);
  assert.match(refused.json.error, /ROBLOX_PLACE_ID/);
  assert.equal(other.asked.length, 0);
});

test('a save is a POST with a place file in it', async () => {
  const roblox = setup(keyed);
  assert.equal((await ask('GET', '/sync/save')).status, 405);
  const empty = await ask('POST', '/sync/save');
  assert.equal(empty.status, 400);
  assert.match(empty.json.error, /not a place file/);
  assert.equal(roblox.asked.length, 0);
  assert.equal((await ask('GET', '/sync/elsewhere')).status, 404);
});

test('what Roblox refuses reaches the page in words, without the key', async () => {
  const roblox = setup(keyed);
  roblox.granted = new Set([scopes.asset]);
  const refused = await ask('POST', '/sync/save', edited);
  assert.equal(refused.status, 502);
  assert.match(refused.json.error, /HTTP 403/);
  assert.match(refused.json.error, /universe-places:write/);
  assert(!refused.json.error.includes('test-key'));
});

test('a save whose outcome is not known is told to the page as such', async () => {
  const roblox = setup(keyed);
  const real = roblox.fetch;
  globalThis.fetch = async (url, init) => {
    if (init.method === 'PATCH') {
      await real(url, init);
      return new Response('', { status: 504 });
    }
    return real(url, init);
  };
  const lost = await ask('POST', '/sync/save', edited);
  assert.equal(lost.status, 502);
  assert.equal(lost.json.unknown, true);
  assert.match(lost.json.error, /may or may not have its new version/);
  // A plain refusal is not in doubt.
  const other = setup(keyed);
  other.granted = new Set([scopes.asset]);
  assert(!('unknown' in (await ask('POST', '/sync/save', edited)).json));
});

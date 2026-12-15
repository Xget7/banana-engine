// No browser, credentials, local worlds or external services required.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { openPacks } from '../server/world-packs.mjs';

const { client, format, valid, key } = globalThis.RookPacks;
const a = Buffer.from('world version 1'),
  b = Buffer.from('world version 2');
const url = (n) =>
  'https://fts.rbxcdn.com/v2/sc0/' + n.toString(16).padStart(32, '0') + '?signed=DO_NOT_PERSIST';
const body = Buffer.concat([Buffer.from('version 4.00\n'), Buffer.alloc(1024, 7)]);
const request = (world, n) => ({
  headers: { 'x-world-pack': world, 'x-relay-method': 'GET', 'x-relay-url': url(n) },
});
const answer = { status: 200, body };
const get = (c, n) =>
  c
    .fetch('relay', { method: 'POST', headers: { 'x-relay-method': 'GET', 'x-relay-url': url(n) } })
    .then(async (r) => Buffer.from(await r.arrayBuffer()));

async function fixture(t) {
  const dir = await mkdtemp(join(tmpdir(), 'world-packs-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}
async function serve(t, packs) {
  let direct = 0;
  const server = createServer((req, res) => {
    if (req.url === '/relay') {
      direct++;
      packs.capture(req, answer);
      res.writeHead(200, { 'x-relay': '1' }).end(body);
    } else packs.route(req, res, req.url.slice(1)).catch(() => res.destroy());
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  t.after(() => {
    server.close();
    server.closeAllConnections();
  });
  const origin = 'http://127.0.0.1:' + server.address().port + '/';
  const open = () => client(packs.world, (name, init) => fetch(origin + name, init));
  return { open, direct: () => direct, origin };
}
test('cold direct path, atomic publication, parallel tabs, warm block and binary parity', async (t) => {
  const dir = await fixture(t),
    packs = await openPacks(dir, a);
  const server = await serve(t, packs);
  const clients = [server.open(), server.open()];
  await Promise.all(clients.map((c) => c.loaded));
  for (const c of clients) assert.equal(c.stats.entries, 0);
  const results = await Promise.all(clients.flatMap((c) => [get(c, 1), get(c, 2)]));
  for (const data of results) assert.deepEqual(data, body);
  assert.equal(server.direct(), 4);
  assert.equal(packs.index().entries.length, 0);
  await Promise.all([packs.flush(), packs.flush()]);
  assert.equal(packs.stats.writes, 1);
  assert.equal(packs.stats.rawBytes, body.length);
  assert(packs.stats.storedBytes < body.length);
  const folder = join(dir, format);
  const listing = await readdir(folder);
  assert.equal(listing.length, 2);
  for (const f of listing) assert(!(await readFile(join(folder, f))).includes('DO_NOT_PERSIST'));
  const warm = server.open();
  await warm.loaded;
  const hits = await Promise.all([get(warm, 1), get(warm, 2), get(warm, 1)]);
  for (const data of hits) assert.deepEqual(data, body);
  assert.equal(warm.stats.blocks, 1);
  assert.equal(warm.stats.hits, 3);
  assert.equal(server.direct(), 4);
  assert.equal(clients[0].stats.entries, 0, 'a running tab never switches manifests');
  const again = await openPacks(dir, a);
  again.capture(request(again.world, 1), answer);
  await again.flush();
  assert.equal(again.stats.writes, 0);
  assert.deepEqual(again.index(), packs.index());
});
test('exact world bytes scope both the manifest and object access', async (t) => {
  const dir = await fixture(t),
    first = await openPacks(dir, a);
  first.capture(request(first.world, 1), answer);
  await first.flush();
  const second = await openPacks(dir, b);
  assert(!second.matches(a) && second.matches(b));
  assert.equal(second.index().entries.length, 0);
  second.capture(request(first.world, 1), answer);
  await second.flush();
  assert.equal(second.stats.writes, 0);
  const { origin } = await serve(t, second);
  const id = first.index().entries[0][1];
  for (const path of [first.world + '/index', second.world + '/' + id, second.world + '/unknown']) {
    assert.equal((await fetch(origin + 'packs/' + path)).status, 404);
  }
  second.capture(request(second.world, 1), answer);
  await second.flush();
  assert.equal(second.index().entries[0][1], id);
  assert.equal((await readdir(join(dir, format))).filter((f) => f.endsWith('.gz')).length, 1);
  assert(!valid({ ...first.index(), format: 'next' }, first.world));
  assert(!valid({ ...first.index(), entries: [[key(url(1)), id, 0, 1e9, id]] }, first.world));
});
test('ineligible methods, APIs, credentials, response types and errors never enter a pack', async (t) => {
  const store = await openPacks(await fixture(t), a);
  for (const target of [
    'https://users.roblox.com/v1/users/1',
    'https://evil.example/x',
    'https://fts.rbxcdn.com/avatar/123',
    'https://u:p@fts.rbxcdn.com/sc0/' + 'a'.repeat(32),
  ]) {
    const req = request(store.world, 1);
    req.headers['x-relay-url'] = target;
    store.capture(req, answer);
  }
  for (const h of [
    { 'x-relay-method': 'POST' },
    { 'x-relay-h-cookie': 'secret' },
    { 'x-relay-h-authorization': 'Bearer X' },
    { 'x-relay-h-range': 'bytes=0-10' },
  ]) {
    const req = request(store.world, 1);
    Object.assign(req.headers, h);
    store.capture(req, answer);
  }
  for (const response of [
    { status: 404, body },
    { status: 200, body: Buffer.from('{"errors":[] }') },
    { status: 200, body: Buffer.alloc(3e6) },
  ]) {
    store.capture(request(store.world, 1), response);
  }
  await store.flush();
  assert.equal(store.stats.entries, 0);
});
test('tampered block falls back, broken index starts clean, quota keeps direct path', async (t) => {
  const dir = await fixture(t),
    store = await openPacks(dir, a);
  store.capture(request(store.world, 1), answer);
  await store.flush();
  const { open, direct } = await serve(t, store),
    c = open();
  await c.loaded;
  const id = store.index().entries[0][1];
  await writeFile(join(dir, format, id + '.gz'), Buffer.from('broken'));
  assert.deepEqual(await get(c, 1), body);
  assert.equal(c.stats.failures, 1);
  assert.equal(direct(), 1);
  await store.flush();
  const next = open();
  await next.loaded;
  assert.deepEqual(await get(next, 1), body);
  assert.equal(next.stats.hits, 1);
  await writeFile(join(dir, format, store.world + '.json'), '{');
  const repaired = await openPacks(dir, a, { limit: 32 });
  assert.equal(repaired.stats.entries, 0);
  repaired.capture(request(repaired.world, 1), answer);
  await repaired.flush();
  assert.equal(repaired.stats.writes, 0);
  assert.equal(repaired.stats.failures, 2);
});
test('timeout or incompatible manifest never blocks a direct request', async () => {
  let direct = 0;
  const c = client('a'.repeat(64), async (name) => {
    if (name === 'relay') {
      direct++;
      return new Response(body);
    }
    return Response.json({ format: 'future', entries: [] });
  });
  assert.deepEqual(await get(c, 1), body);
  await c.loaded;
  assert.deepEqual(await get(c, 1), body);
  assert.equal(c.stats.failures, 1);
  assert.equal(direct, 2);
});

test('the lab serves only this world and captures replay bytes without a browser', {
  timeout: 8000,
}, async (t) => {
  const dir = await fixture(t),
    world = join(dir, 'world.rbxl');
  await writeFile(world, a);
  const target = new URL(url(5));
  const cache = join(
    dir,
    createHash('sha256')
      .update(target.origin + target.pathname)
      .digest('hex'),
  );
  await writeFile(cache, body);
  await writeFile(cache + '.json', JSON.stringify({ status: 200, headers: [], at: 0 }));
  const child = spawn(
    process.execPath,
    [fileURLToPath(new URL('../run.mjs', import.meta.url)), 'play', '--serve'],
    {
      env: { WORLD: world, WORLD_PACKS: dir, RELAY_REPLAY: '1', RELAY_CACHE: dir, PORT: '0' },
      stdio: ['ignore', 'pipe', 'inherit'],
    },
  );
  t.after(async () => {
    if (child.exitCode === null) {
      child.kill();
      await once(child, 'exit');
    }
  });
  const origin = String((await once(child.stdout, 'data'))[0]).trim() + '/';
  const direct = (name, init) => fetch(origin + name, init);
  const got = await direct('world');
  const id = got.headers.get('x-world-pack');
  assert.equal(id, createHash('sha256').update(a).digest('hex'));
  assert.equal(
    (await direct('packs/' + id + '/index', { headers: { origin: 'https://example.net' } })).status,
    403,
  );
  const cold = client(id, direct);
  await cold.loaded;
  assert.deepEqual(await get(cold, 5), body);
  assert.equal(cold.stats.hits, 0);
  const stats = async () => await (await direct('relay-stats')).json();
  for (let i = 0; i < 60 && !(await stats()).packs.entries; i++)
    await new Promise((done) => setTimeout(done, 25));
  const warm = client(id, direct);
  await warm.loaded;
  assert.deepEqual(await get(warm, 5), body);
  assert.equal(warm.stats.hits, 1);
  assert.equal((await stats()).fromDisk, 1);
  await writeFile(world, b);
  assert.equal((await direct('world')).headers.get('x-world-pack'), null);
});

test('an evicted block falls back to the single asset instead of a repeated download', async () => {
  const digest = (data) => createHash('sha256').update(data).digest('hex');
  const world = digest(a);
  const data = Array.from({ length: 9 }, (_, i) => Buffer.from('binary-data-' + i));
  const blocks = new Map(data.map((buf) => [digest(buf), buf]));
  const entries = data.map((buf, i) => [key(url(i)), digest(buf), 0, buf.length, digest(buf)]);
  let reads = 0,
    singles = 0;
  const c = client(world, async (path) => {
    if (path.endsWith('/index')) return Response.json({ format, world, entries });
    if (path === 'relay') {
      singles++;
      return new Response(data[0]);
    }
    reads++;
    return new Response(blocks.get(path.split('/').at(-1)));
  });
  await c.loaded;
  for (let i = 0; i < data.length; i++) assert.deepEqual(await get(c, i), data[i]);
  assert.deepEqual(await get(c, 0), data[0]);
  assert.equal(reads, 9);
  assert.equal(singles, 1);
  assert.equal(c.stats.evictedMisses, 1);
  assert.equal(c.stats.failures, 0);
});

test('only verified pack entries are offered to preparation, with duplicate inputs removed', async (t) => {
  const packs = await openPacks(await fixture(t), a);
  for (const n of [1, 2]) packs.capture(request(packs.world, n), answer);
  await packs.flush();
  const browser = (await serve(t, packs)).open();
  await browser.loaded;
  const candidates = await Array.fromAsync(browser.assets());
  assert.equal(candidates.length, 1);
  assert.equal(candidates[0][0], 1);
  assert.deepEqual(Buffer.from(candidates[0][1]), body);
  const index = structuredClone(packs.index());
  index.entries[0][4] = 'f'.repeat(64);
  index.entries.length = 1;
  const corrupt = client(packs.world, async (name) =>
    name.endsWith('/index') ? Response.json(index) : new Response(body),
  );
  await corrupt.loaded;
  assert.deepEqual(await Array.fromAsync(corrupt.assets()), []);
});

test('local package speculation bounds reads and drops bad replies', async () => {
  const ready = new Map();
  const reads = [];
  const entries = [
    ['sounds/stereo.ogg', 4],
    ['pos.mesh', 3],
    ['bad.mesh', 5],
    ['missing.mesh', 2],
    ['tooBig.mesh', 1024 * 1024 * 11],
    ['PlatformContent/pc/textures/sky/sky512_up.tex', 3],
    ['ExtraContent/models/ServerCoreScripts.rbxm', 4],
  ];
  await RookPacks.prefetch(entries, ready, async (path) => {
    reads.push(path);
    if (path.includes('missing')) throw Error('offline');
    return new Response(path.includes('stereo') ? 'OggS' : 'abc');
  });
  assert.equal(reads.length, 5);
  assert.equal(ready.size, 3);
  const kinds = (await Array.fromAsync(RookPacks.inputs(ready))).map(([kind]) => kind).sort();
  assert.deepEqual(kinds, [1, 2, 4]);
});

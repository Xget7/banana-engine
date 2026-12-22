import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { pathToFileURL } from 'node:url';
import addon from '../addon.mjs';

function moduleFile(t, source) {
  const dir = mkdtempSync(join(tmpdir(), 'banana-control-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const file = join(dir, 'adapter #1.mjs');
  writeFileSync(file, source);
  return file;
}

async function editor(t, entry) {
  const previous = process.env.CITY_CONTROL;
  if (entry) process.env.CITY_CONTROL = entry;
  else delete process.env.CITY_CONTROL;
  let app;
  try {
    app = await addon({ manual: true, world: 'synthetic-test-world' });
  } finally {
    if (previous === undefined) delete process.env.CITY_CONTROL;
    else process.env.CITY_CONTROL = previous;
  }
  const server = createServer((req, res) => {
    if (!app.route(req, res, { path: req.url.slice(1), origin })) res.writeHead(404).end();
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const origin = 'http://127.0.0.1:' + server.address().port;
  t.after(() => {
    server.close();
    server.closeAllConnections();
    app.close();
  });
  const request = (path, headers = {}, method = path === '/api/turn' ? 'POST' : 'GET') =>
    fetch(origin + path, {
      method,
      headers: { 'sec-fetch-site': 'same-origin', origin, ...headers },
    });
  return { request, origin, close: app.close };
}

test('offline editor has local routes and returns 503 for both control endpoints', async (t) => {
  const { request } = await editor(t);
  assert.equal((await request('/api/turn')).status, 503);
  assert.equal((await request('/api/hud')).status, 503);
  assert.equal((await request('/api/other')).status, 404);
  assert.equal((await request('/opening')).status, 204);
});

test('invalid and incompatible control modules produce a diagnostic and leave AI disabled', async (t) => {
  const warnings = t.mock.method(console, 'warn', () => {});
  const handler = 'export function handle(req, res) { res.end("called"); }';
  for (const entry of [
    './relative.mjs',
    'https://example.invalid/test.mjs',
    'file://example.invalid/test.mjs',
    'data:text/javascript,' +
      encodeURIComponent('export const version="banana-control-v1";' + handler),
    moduleFile(t, 'export const version="banana-control-v2";' + handler),
    moduleFile(t, 'export const version="banana-control-v1";'),
    moduleFile(t, 'export const version="banana-control-v1", shutdown=true;' + handler),
    moduleFile(t, 'export const version="banana-control-v1", openPhotos=true;' + handler),
    moduleFile(t, 'throw Error("private configuration");'),
  ]) {
    const { request } = await editor(t, entry);
    assert.equal((await request('/api/turn')).status, 503, entry);
  }
  assert.equal(warnings.mock.callCount(), 9);
  for (const { arguments: args } of warnings.mock.calls) {
    assert.match(args.join(' '), /CITY_CONTROL/);
    assert.doesNotMatch(args.join(' '), /private configuration/);
  }
});

test('an absolute module receives only valid same-origin requests and closes the event stream', async (t) => {
  const file = moduleFile(
    t,
    `
    export const version = 'banana-control-v1';
    export let calls = 0, closures = 0;
    let stream;
    export async function handle(req, res, path, origin) {
      calls++;
      if (path === 'api/turn') return res.end(req.method + ' ' + path + ' ' + origin);
      stream = res;
      res.writeHead(200, {'content-type':'text/event-stream'});
      res.write('data: ready\\n\\n');
    }
    export function shutdown() { closures++; stream?.end(); }
  `,
  );
  const { request, origin, close } = await editor(t, file);
  const stub = await import(pathToFileURL(file).href);
  for (const path of ['/api/hud', '/api/turn']) {
    assert.equal((await request(path, { origin: 'https://example.invalid' })).status, 403);
    assert.equal((await request(path, { 'sec-fetch-site': 'cross-site' })).status, 403);
  }
  assert.equal((await request('/api/turn', { origin: '' })).status, 403);
  assert.equal((await request('/api/turn', {}, 'GET')).status, 405);
  assert.equal(stub.calls, 0);
  assert.equal(await (await request('/api/turn')).text(), 'POST api/turn ' + origin);
  const hud = await request('/api/hud', { accept: 'text/event-stream' });
  assert.equal(hud.headers.get('content-type'), 'text/event-stream');
  close();
  close();
  assert.equal(await hud.text(), 'data: ready\n\n');
  assert.equal(stub.closures, 1);
  assert.equal(stub.calls, 2);
  assert.equal((await request('/api/turn')).status, 503);
});

test('file URLs work with an adapter that omits shutdown', async (t) => {
  const file = moduleFile(
    t,
    `
    export const version = 'banana-control-v1';
    export async function handle(req, res) { res.writeHead(202).end(); }
  `,
  );
  const { request } = await editor(t, pathToFileURL(file).href);
  assert.equal((await request('/api/turn')).status, 202);
});

test('GET can omit Origin and the adapter observes a cancelled event stream', {
  timeout: 5000,
}, async (t) => {
  const file = moduleFile(
    t,
    `
    export const version = 'banana-control-v1';
    const {promise, resolve} = Promise.withResolvers();
    export const disconnected = promise;
    export function handle(req, res) {
      res.on('close', resolve);
      res.writeHead(200, {'content-type':'text/event-stream'});
      res.write('data: live\\n\\n');
    }
  `,
  );
  const { origin } = await editor(t, file);
  const stub = await import(pathToFileURL(file).href);
  const hud = await fetch(origin + '/api/hud', {
    headers: { 'sec-fetch-site': 'same-origin', accept: 'text/event-stream' },
  });
  assert.equal(hud.status, 200);
  await hud.body.cancel();
  await stub.disconnected;
});

test('an adapter that takes photos gets the photographer and its same-origin reads', async (t) => {
  const file = moduleFile(
    t,
    `
    export const version = 'banana-control-v1';
    export let taker;
    export function openPhotos(take) { taker = take; }
    export function handle(req, res, path) { res.end(req.method + ' ' + path); }
  `,
  );
  const { request, origin } = await editor(t, file);
  const stub = await import(pathToFileURL(file).href);
  assert.equal(stub.taker?.name, 'photograph');
  const path = '/api/photos/job/0123456789abcdef/0';
  const image = await fetch(origin + path, { headers: { 'sec-fetch-site': 'same-origin' } });
  assert.equal(await image.text(), 'GET ' + path.slice(1));
  assert.equal((await request(path, { 'sec-fetch-site': 'cross-site' })).status, 403);
  assert.equal((await request(path, { origin: 'https://example.invalid' })).status, 403);
  assert.equal((await request(path, {}, 'POST')).status, 405);
});

test('an adapter without photos serves no photo address', async (t) => {
  const file = moduleFile(
    t,
    `
    export const version = 'banana-control-v1';
    export function handle(req, res) { res.end('called'); }
  `,
  );
  for (const entry of [file, undefined]) {
    const { request } = await editor(t, entry);
    assert.equal((await request('/api/photos/job/0123456789abcdef/0')).status, 404);
  }
});

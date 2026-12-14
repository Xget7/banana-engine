// The Open Cloud client's rules, with Roblox played by a stand-in (roblox-standin.mjs): `node --test tests/opencloud.test.mjs`.

import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { gzipSync } from 'node:zlib';
import { OpenCloudError, openCloud, placeFormat } from '../server/opencloud.mjs';
import { scopes, standIn } from './roblox-standin.mjs';

// A binary place file's first and last bytes, with filler between.
const binary = Buffer.concat([
  Buffer.from('<roblox!\x89\xff\r\n\x1a\n\0\0', 'latin1'),
  Buffer.alloc(40, 7),
  Buffer.from('END\0\0\0\0\0\x09\0\0\0\0\0\0\0</roblox>', 'latin1'),
]);
const xml = Buffer.from('<roblox version="4"><Item class="Workspace"/></roblox>');
// A Roblox with place 777 in universe 55 and an image, and a client that never really waits: `waited` is how long it would have.
function setup(options = {}) {
  const roblox = standIn({
    places: { 777: { universe: 55, bytes: binary } },
    assets: { 11: Buffer.from('png bytes') },
    ...options,
  });
  globalThis.fetch = roblox.fetch;
  const waited = [];
  const cloud = openCloud({
    key: options.clientKey ?? 'test-key',
    wait: async (ms) => {
      waited.push(ms);
    },
  });
  return { roblox, cloud, waited };
}
const failure = async (promise, pattern) => {
  const error = await promise.then(
    () => assert.fail('it did not fail'),
    (e) => e,
  );
  assert(error instanceof OpenCloudError, String(error.stack));
  if (pattern) assert.match(error.message, pattern);
  return error;
};

test('a file is a place by how it starts', () => {
  assert.equal(placeFormat(binary), 'rbxl');
  assert.equal(placeFormat(xml), 'rbxlx');
  assert.equal(placeFormat(Buffer.from('﻿  <roblox xmlns="x"></roblox>')), 'rbxlx');
  assert.equal(placeFormat(Buffer.from('<html>')), undefined);
  // A file cut short, or one that only starts as a place does, is no place: it would replace a good version with a broken one.
  assert.equal(placeFormat(binary.subarray(0, binary.length - 5)), undefined);
  assert.equal(placeFormat(xml.subarray(0, 30)), undefined);
  assert.equal(placeFormat(Buffer.from('<roblox!and then anything at all')), undefined);
  assert.equal(placeFormat(Buffer.concat([xml, Buffer.from('\r\n')])), 'rbxlx');
  assert.equal(placeFormat(Buffer.alloc(0)), undefined);
});

test('an asset comes from where Open Cloud says it is, and the key goes to Open Cloud alone', async () => {
  const { roblox, cloud } = setup();
  assert.equal(String(await cloud.asset(11)), 'png bytes');
  const [where, file] = roblox.asked;
  assert.equal(where.url, 'https://apis.roblox.com/asset-delivery-api/v1/assetId/11');
  assert.equal(where.headers['x-api-key'], 'test-key');
  assert.match(file.url, /^https:\/\/sc0\.rbxcdn\.com\//);
  assert(!('x-api-key' in file.headers), 'the CDN was sent the key');
  assert.equal(file.headers['accept-encoding'], 'gzip', 'the reference asks for gzip');
});

test('a place is pulled by its id, at a version when one is asked for', async () => {
  const { roblox, cloud } = setup();
  const latest = await cloud.place(777);
  assert.equal(latest.format, 'rbxl');
  assert.deepEqual(latest.bytes, binary);
  roblox.places.get('777').versions.push({ bytes: xml, published: false });
  assert.equal((await cloud.place(777)).format, 'rbxlx');
  assert.deepEqual((await cloud.place(777, 1)).bytes, binary);
  assert.equal(
    roblox.asked.at(-2).url,
    'https://apis.roblox.com/asset-delivery-api/v1/assetId/777/version/1',
  );
});

test('bytes that arrive gzipped are unpacked, and bytes that are no place are refused', async () => {
  const { cloud } = setup({
    assets: { 12: gzipSync(binary), 13: Buffer.from('<html>sign in</html>') },
  });
  assert.deepEqual(await cloud.asset(12), binary);
  await failure(cloud.place(13), /not a place file/);
});

test('a link that leaves Roblox is not followed', async () => {
  const { roblox, cloud } = setup();
  const real = roblox.fetch;
  globalThis.fetch = async (url, init) =>
    String(url).includes('asset-delivery-api')
      ? Response.json({ location: 'https://example.com/steal' })
      : real(url, init);
  const before = roblox.asked.length;
  await failure(cloud.asset(11), /not one of Roblox's hosts/);
  assert.equal(roblox.asked.length, before, 'nothing was fetched');
});

test('a place is saved as the publishing guide says: two form fields, then the upload is watched to its end', async () => {
  const { roblox, cloud, waited } = setup();
  roblox.slow = 2;
  const saved = await cloud.save({ placeId: 777, bytes: xml });
  assert.deepEqual(saved, { version: 2, published: false });
  const [upload, ...polls] = roblox.asked;
  assert.equal(upload.method, 'PATCH');
  assert.equal(upload.url, 'https://apis.roblox.com/assets/v1/assets/777');
  assert(!('content-type' in upload.headers), 'the form sets its own boundary');
  assert.deepEqual(JSON.parse(upload.body.get('request')), {
    assetId: 777,
    assetType: 'Place',
    published: false,
  });
  const file = upload.body.get('fileContent');
  assert.equal(file.type, 'application/xml');
  assert.deepEqual(Buffer.from(await file.arrayBuffer()), xml);
  assert.equal(polls.length, 3);
  assert(
    polls.every((poll) =>
      /^https:\/\/apis\.roblox\.com\/assets\/v1\/operations\/[\w-]+$/.test(poll.url),
    ),
  );
  // The reference's pattern for long operations: wait a second, then twice as long each time.
  assert.deepEqual(waited, [1000, 2000, 4000]);
  assert.deepEqual(roblox.places.get('777').versions.at(-1), { bytes: xml, published: false });
  // Published only when asked, and a binary place goes as bytes.
  assert.deepEqual(await cloud.save({ placeId: 777, bytes: binary, publish: true }), {
    version: 3,
    published: true,
  });
  const again = roblox.asked.findLast((request) => request.method === 'PATCH');
  assert.equal(JSON.parse(again.body.get('request')).published, true);
  assert.equal(again.body.get('fileContent').type, 'application/octet-stream');
});

test('the older route saves a place too, when asked for by name', async () => {
  const { roblox, cloud } = setup();
  assert.deepEqual(
    await cloud.save({ placeId: 777, universeId: 55, bytes: xml, via: 'versions' }),
    { version: 2, published: false },
  );
  const sent = roblox.asked.at(-1);
  assert.equal(
    sent.url,
    'https://apis.roblox.com/universes/v1/55/places/777/versions?versionType=Saved',
  );
  assert.equal(sent.headers['content-type'], 'application/xml');
  assert.deepEqual(
    await cloud.save({
      placeId: 777,
      universeId: 55,
      bytes: binary,
      publish: true,
      via: 'versions',
    }),
    { version: 3, published: true },
  );
  assert.match(roblox.asked.at(-1).url, /versionType=Published$/);
  await failure(cloud.save({ placeId: 777, bytes: xml, via: 'versions' }), /universe/);
});

test('nothing but a place file is sent, and an upload Roblox rejects fails with its reason', async () => {
  const { roblox, cloud } = setup();
  await failure(
    cloud.save({ placeId: 777, bytes: Buffer.from('not a place') }),
    /not a place file/,
  );
  assert.equal(roblox.asked.length, 0, 'nothing was sent');
  roblox.places.delete('777');
  await failure(cloud.save({ placeId: 777, bytes: xml }), /HTTP 400.*Invalid asset/);
});

test('a refusal names the permission the key lacks, and never the key', async () => {
  const { roblox, cloud } = setup();
  roblox.granted = new Set([scopes.asset, scopes.save]);
  const publish = await failure(
    cloud.save({ placeId: 777, bytes: xml, publish: true }),
    /HTTP 403/,
  );
  assert.match(publish.message, /universe:publish/);
  assert.equal(publish.status, 403);
  const run = await failure(
    cloud.run({ universeId: 55, placeId: 777, script: 'return 1' }),
    /universe\.place\.luau-execution-session:write/,
  );
  assert.equal(run.scope, scopes.run);
  const wrong = setup({ clientKey: 'secret-wrong-key' });
  const denied = await failure(wrong.cloud.asset(11), /HTTP 401/);
  assert(
    !denied.message.includes('secret-wrong-key') &&
      !String(denied.stack).includes('secret-wrong-key'),
    'the key was printed',
  );
  assert.throws(() => openCloud({ key: '' }), /no Open Cloud key/);
});

test('a script runs on Roblox: made, watched until it ends, then its values and its prints are read', async () => {
  const { roblox, cloud } = setup({
    luau: (script) => ({ results: [script.length, ['a', 'b']], logs: ['one', 'two', 'three'] }),
  });
  roblox.slow = 2;
  const done = await cloud.run({
    universeId: 55,
    placeId: 777,
    script: 'return 1',
    timeoutSeconds: 30,
  });
  assert.equal(done.state, 'COMPLETE');
  assert.deepEqual(done.results, [8, ['a', 'b']]);
  // The stand-in gives two lines a page.
  assert.deepEqual(done.logs, ['one', 'two', 'three']);
  assert.equal(done.version, 1);
  const [made, ...rest] = roblox.asked;
  assert.equal(
    made.url,
    'https://apis.roblox.com/cloud/v2/universes/55/places/777/luau-execution-session-tasks',
  );
  assert.deepEqual(JSON.parse(made.body), { script: 'return 1', timeout: '30s' });
  assert.equal(made.headers['content-type'], 'application/json');
  const reads = rest.filter((request) => !request.url.includes('/logs'));
  assert.equal(reads.length, 3);
  assert(reads.every((read) => read.url === 'https://apis.roblox.com/cloud/v2/' + done.path));
  assert.equal(
    rest.filter((request) => request.url.includes('/logs')).length,
    2,
    'the logs took two pages',
  );
  // A version asked for is the version run.
  roblox.places.get('777').versions.push({ bytes: xml, published: false });
  await cloud.run({ universeId: 55, placeId: 777, version: 1, script: 'return 2' });
  assert.match(
    roblox.asked.find((request) => request.body === '{"script":"return 2"}').url,
    /\/places\/777\/versions\/1\/luau-execution-session-tasks$/,
  );
});

test('a script that fails comes back as Roblox tells it, with what it printed first', async () => {
  const { cloud } = setup({
    luau: () => ({ error: { code: 'SCRIPT_ERROR', message: 'Script:1: boom' }, logs: ['before'] }),
  });
  const done = await cloud.run({ universeId: 55, placeId: 777, script: 'error("boom")' });
  assert.equal(done.state, 'FAILED');
  assert.deepEqual(done.error, { code: 'SCRIPT_ERROR', message: 'Script:1: boom' });
  assert.deepEqual(done.logs, ['before']);
  assert.deepEqual(done.results, []);
});

test('a task that never ends is given up on, and a path that is not a task is not read', async () => {
  const { roblox, cloud } = setup();
  roblox.slow = Infinity;
  await failure(
    cloud.run({ universeId: 55, placeId: 777, script: 'while true do end', timeoutSeconds: 10 }),
    /still PROCESSING/,
  );
  const real = roblox.fetch;
  globalThis.fetch = async (url, init) =>
    init.method === 'POST'
      ? Response.json({ path: '../../assets/v1/assets/1', state: 'QUEUED' })
      : real(url, init);
  await failure(cloud.run({ universeId: 55, placeId: 777, script: 'return 1' }), /no task path/);
});

test('a busy Roblox is asked again, a second later and then twice as late; a request that changes things is not repeated on a failure', async () => {
  const { roblox, cloud, waited } = setup();
  roblox.busy = 2;
  assert.equal(String(await cloud.asset(11)), 'png bytes');
  assert.deepEqual(waited, [1000, 2000]);
  // Busy for good: it gives up and says so.
  roblox.busy = Infinity;
  const busy = await failure(cloud.asset(11), /HTTP 429/);
  assert.equal(busy.status, 429);
  // The answer to a save is lost on the way: the place may have its new version, so the save is not sent twice.
  roblox.busy = 0;
  const real = roblox.fetch;
  let sent = 0;
  globalThis.fetch = async (url, init) => {
    if (init.method === 'PATCH') {
      sent++;
      throw new TypeError('fetch failed');
    }
    return real(url, init);
  };
  await failure(cloud.save({ placeId: 777, bytes: xml }), /could not be reached/);
  assert.equal(sent, 1);
});

test('sent elsewhere by Open Cloud, the client does not go, so the key stays with Roblox', async () => {
  for (const ask of [
    (cloud) => cloud.asset(11),
    (cloud) => cloud.save({ placeId: 777, bytes: binary }),
    (cloud) => cloud.run({ universeId: 55, placeId: 777, script: 'return 1' }),
  ]) {
    const { roblox, cloud } = setup();
    roblox.moved = 'https://elsewhere.example/keys';
    await failure(ask(cloud), /HTTP 307/);
    assert.deepEqual(
      roblox.asked.filter(({ url }) => !url.startsWith('https://apis.roblox.com/')),
      [],
      'the request went on to another host',
    );
  }
});

test("sent on by the CDN, the client goes to another of Roblox's hosts and to no other", async () => {
  const { roblox, cloud } = setup();
  await cloud.asset(11);
  const file = new URL(roblox.asked.at(-1).url);
  roblox.detour = 'https://c7.rbxcdn.com' + file.pathname + file.search;
  assert.equal(String(await cloud.asset(11)), 'png bytes');
  assert.equal(new URL(roblox.asked.at(-1).url).hostname, 'c7.rbxcdn.com');
  roblox.detour = 'https://elsewhere.example/file';
  await failure(cloud.asset(11), /elsewhere\.example, which is not one of Roblox's hosts/);
  roblox.detour = 'http://sc0.rbxcdn.com/plain';
  await failure(cloud.asset(11), /not one of Roblox's hosts|not over https/);
  assert.deepEqual(
    roblox.asked.filter(({ url }) => !/^https:\/\/[\w.]+\.(roblox|rbxcdn)\.com\//.test(url)),
    [],
    'a request left Roblox',
  );
});

test('a save whose outcome is not known is told apart from one Roblox refused', async () => {
  const rules = /may or may not have its new version/;
  // The gateway fails after the file went out: Roblox may have taken it. It is not sent again.
  {
    const { roblox, cloud } = setup();
    const real = roblox.fetch;
    let sent = 0;
    globalThis.fetch = async (url, init) => {
      if (init.method === 'PATCH') {
        sent++;
        await real(url, init);
        return new Response('', { status: 502 });
      }
      return real(url, init);
    };
    const lost = await failure(cloud.save({ placeId: 777, bytes: xml }), rules);
    assert.equal(lost.unknown, true);
    assert.equal(lost.status, 502);
    assert.equal(sent, 1);
    assert.equal(
      roblox.places.get('777').versions.length,
      2,
      'the stand-in took the file, as Roblox may',
    );
  }
  // No answer at all.
  {
    const { roblox, cloud } = setup();
    const real = roblox.fetch;
    globalThis.fetch = async (url, init) => {
      if (init.method === 'PATCH') throw new TypeError('fetch failed');
      return real(url, init);
    };
    assert.equal((await failure(cloud.save({ placeId: 777, bytes: xml }), rules)).unknown, true);
    globalThis.fetch = async (url, init) => {
      if (init.method === 'POST') throw new TypeError('fetch failed');
      return real(url, init);
    };
    assert.equal(
      (
        await failure(
          cloud.save({ placeId: 777, universeId: 55, bytes: xml, via: 'versions' }),
          rules,
        )
      ).unknown,
      true,
    );
  }
  // The file is taken, and then the upload cannot be watched, or does not end in time.
  {
    const { roblox, cloud } = setup();
    const real = roblox.fetch;
    globalThis.fetch = async (url, init) =>
      String(url).includes('/operations/') ? new Response('', { status: 500 }) : real(url, init);
    assert.equal((await failure(cloud.save({ placeId: 777, bytes: xml }), rules)).unknown, true);
  }
  {
    const { roblox, cloud } = setup();
    roblox.slow = Infinity;
    const slow = await failure(cloud.save({ placeId: 777, bytes: xml }), rules);
    assert.equal(slow.unknown, true);
    assert.match(slow.message, /has not finished/);
  }
  // Roblox says no: nothing is in doubt.
  {
    const { roblox, cloud } = setup();
    roblox.granted = new Set([scopes.asset]);
    const refused = await failure(cloud.save({ placeId: 777, bytes: xml }), /HTTP 403/);
    assert(!refused.unknown);
    assert.doesNotMatch(refused.message, rules);
    roblox.granted = new Set(Object.values(scopes));
    roblox.busy = Infinity;
    assert(
      !(await failure(cloud.save({ placeId: 777, bytes: xml }), /HTTP 429/)).unknown,
      'a busy Roblox took nothing in',
    );
  }
});

test('a key with a character no key has is not sent, and is not shown', async () => {
  const roblox = standIn();
  globalThis.fetch = roblox.fetch;
  for (const key of ['secret\rpart', 'secret part', 'secret\0part', 'sécret']) {
    const error = await Promise.resolve()
      .then(() => openCloud({ key }).asset(11))
      .then(
        () => assert.fail('it did not fail'),
        (e) => e,
      );
    assert(error instanceof OpenCloudError, String(error));
    assert.match(error.message, /character no key has/);
    assert(
      !error.message.includes('secret') && !error.message.includes('part'),
      'the key is in the message: ' + error.message,
    );
  }
  assert.equal(roblox.asked.length, 0);
});

test('a refusal with 401 says the key may lack the permission, as well as be wrong', async () => {
  const { cloud } = setup({ clientKey: 'another-key' });
  const refused = await failure(cloud.place(777), /HTTP 401/);
  assert.match(refused.message, /legacy-asset:manage/);
});

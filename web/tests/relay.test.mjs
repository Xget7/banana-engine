// The relay's rules, with Roblox played by a stand-in (no request leaves this machine): `node --test tests/relay.test.mjs`.

import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

const cache = mkdtempSync(join(tmpdir(), 'relay-test-'));
process.env.RELAY_CACHE = cache;
delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
const { relay, relayStats } = await import('../server/relay.mjs');
// The clock the relay reads, so a test can let time pass.
const clock = Date.now;
let ahead = 0;
Date.now = () => clock() + ahead;
process.on('exit', () => rmSync(cache, { recursive: true, force: true }));

const refusal = JSON.stringify({
  errors: [{ code: 403, message: 'Authentication required to access Asset.' }],
});
const anonymous = (id) => 'https://assetdelivery.roblox.com/v2/assetId/' + id;
// Every request the relay made, and Roblox's answers: an asset is refused without a key and located with one.
const asked = [];
// It goes where it is sent, as `fetch` does unless told otherwise, and takes the request's headers along.
globalThis.fetch = async (url, init) => {
  let answer = await roblox(url, init);
  const elsewhere = () =>
    answer.status >= 300 && answer.status < 400 && answer.headers.has('location');
  if (elsewhere() && init.redirect === 'error') throw new TypeError('fetch failed');
  while (elsewhere() && (init.redirect ?? 'follow') === 'follow')
    answer = await roblox(new URL(answer.headers.get('location'), url), init);
  return answer;
};
const roblox = async (url, { method, headers, body }) => {
  asked.push({ url: String(url), method, headers: { ...headers }, body });
  // `moved` is where the next request is sent on to, whoever it was for.
  if (moved) {
    const to = moved;
    moved = undefined;
    return new Response(null, { status: 302, headers: { location: to } });
  }
  const answer = (status, text) =>
    new Response(text, {
      status,
      headers: { 'content-type': 'application/json', 'set-cookie': 'session=1' },
    });
  if (String(url).startsWith('https://assetdelivery.roblox.com/')) return answer(200, refusal);
  if (String(url).startsWith('https://apis.roblox.com/asset-delivery-api/v1/assetId/'))
    return headers['x-api-key'] === 'test-key' || headers.authorization === 'Bearer theirs'
      ? answer(
          200,
          JSON.stringify({
            location: `https://sc0.rbxcdn.com/${headers.authorization ? 'theirs' : 'abc'}?sig=1`,
          }),
        )
      : answer(401, '{}');
  // A user's avatar is whatever `wearing` says now; `down` is Roblox out of reach, or busy.
  if (String(url).startsWith('https://avatar.roblox.com/')) {
    if (down === 'unreachable') throw Error('fetch failed');
    if (down === 'busy') return answer(503, '{}');
    return answer(200, JSON.stringify({ assets: [{ name: wearing }] }));
  }
  return answer(200, 'bytes');
};
let wearing = 'cap',
  down,
  moved;
// One request through the relay as the tab sends it; what the tab gets back.
async function through(target, headers = {}, method = 'GET', body = '', signedIn) {
  const out = {};
  const res = {
    writeHead(status, headers) {
      out.status = status;
      out.headers = headers;
      return this;
    },
    end(body) {
      out.body = body ? String(body) : '';
      out.done = true;
    },
  };
  await relay(
    { headers: { 'x-relay-url': target, 'x-relay-method': method, ...headers } },
    res,
    Buffer.from(body),
    undefined,
    signedIn,
  );
  assert(out.done, 'the relay answered');
  return out;
}

test('only Roblox over https is reachable', async () => {
  for (const target of [
    'https://example.com/x',
    'http://assetdelivery.roblox.com/v2/assetId/1',
    'https://roblox.com.example.com/x',
    'https://notroblox.com/x',
  ]) {
    const before = asked.length;
    assert.equal((await through(target)).status, 403, target);
    assert.equal(asked.length, before, 'nothing was asked for ' + target);
  }
});

test("the tab's own credentials are dropped and no cookie comes back", async () => {
  const answer = await through('https://users.roblox.com/v1/users/1', {
    'x-relay-h-x-api-key': 'stolen',
    'x-relay-h-cookie': 'a=b',
    'x-relay-h-authorization': 'Bearer c',
    'x-relay-h-accept': 'application/json',
  });
  const sent = asked.at(-1).headers;
  assert.equal(sent.accept, 'application/json');
  for (const name of ['x-api-key', 'cookie', 'authorization'])
    assert(!(name in sent), name + ' was forwarded');
  assert(!('set-cookie' in answer.headers));
});

test('without a key a refusal passes through and is asked once', async () => {
  const first = await through(anonymous(11));
  assert.equal(first.body, refusal);
  const before = asked.length;
  assert.equal((await through(anonymous(11))).body, refusal);
  assert.equal(asked.length, before, 'the refusal was answered from disk');
  assert(
    asked.every((request) => !('x-api-key' in request.headers)),
    'no key was sent',
  );
});

test('a signed-in player opens a refused asset, and nothing of it is kept for anyone else', async () => {
  const ask = (token) => through(anonymous(901), {}, 'GET', '', async () => token);
  assert.equal((await ask()).body, refusal);
  assert.equal(
    JSON.parse((await ask('theirs')).body).location,
    'https://sc0.rbxcdn.com/theirs?sig=1',
  );
  const file = 'https://sc0.rbxcdn.com/theirs?sig=1';
  for (let i = 0; i < 2; i++) {
    const before = asked.length;
    assert.equal((await through(file)).body, 'bytes');
    assert.equal(asked.length, before + 1, 'the file is not on disk');
    assert.equal(asked.at(-1).headers.authorization, undefined);
  }
  assert.equal((await ask()).body, refusal, 'signed out, it is refused again');
  assert.equal((await ask('expired')).body, refusal);
  const before = asked.length;
  await through('https://users.roblox.com/v1/users/2', {}, 'GET', '', async () => 'theirs');
  assert.equal(asked.length, before + 1);
  assert.equal(asked.at(-1).headers.authorization, undefined, 'the token goes with assets only');
});

test('with a key a refused asset is asked from Open Cloud, and the key goes nowhere else', async () => {
  process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key';
  try {
    const start = asked.length,
      upgraded = relayStats().upgraded;
    // The refusal kept from before the key does not stand.
    const answer = await through(anonymous(11));
    assert.equal(JSON.parse(answer.body).location, 'https://sc0.rbxcdn.com/abc?sig=1');
    assert.equal(relayStats().upgraded, upgraded + 1);
    const [plain, keyed] = asked.slice(start);
    assert.equal(plain.url, anonymous(11));
    assert(!('x-api-key' in plain.headers), 'the anonymous request carried the key');
    assert.equal(keyed.url, 'https://apis.roblox.com/asset-delivery-api/v1/assetId/11');
    assert.equal(keyed.headers['x-api-key'], 'test-key');
    // A version asked for is the version asked from Open Cloud.
    await through(anonymous('12/version/3'));
    assert.equal(
      asked.at(-1).url,
      'https://apis.roblox.com/asset-delivery-api/v1/assetId/12/version/3',
    );
    // The file itself comes from the CDN without the key.
    await through('https://sc0.rbxcdn.com/abc?sig=1');
    assert(!('x-api-key' in asked.at(-1).headers), 'the CDN was sent the key');
    assert(!JSON.stringify(answer.headers).includes('test-key'), 'the tab was sent the key');
  } finally {
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
  }
});

test('a key Roblox turns down leaves the refusal as it was, says so, and another key asks again', async () => {
  const said = [],
    error = console.error;
  console.error = (line) => said.push(line);
  process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'wrong-key';
  try {
    const before = relayStats().turnedDown;
    assert.equal((await through(anonymous(13))).body, refusal);
    assert.equal((await through(anonymous(14))).body, refusal);
    assert.equal(relayStats().turnedDown, before + 2);
    assert.equal(said.length, 1, 'said once');
    assert.match(said[0], /HTTP 401/);
    assert(!said[0].includes('wrong-key'), 'the key was printed');
    // The same key again within minutes: from disk. Another key: asked at once.
    const asks = asked.length;
    await through(anonymous(13));
    assert.equal(asked.length, asks);
    process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key';
    assert.equal(
      JSON.parse((await through(anonymous(13))).body).location,
      'https://sc0.rbxcdn.com/abc?sig=1',
    );
  } finally {
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
    console.error = error;
  }
});

test('what the API says of a user is asked again after minutes, and the last answer stands while Roblox is away', async () => {
  const avatar = 'https://avatar.roblox.com/v1/users/1/avatar',
    worn = async () => JSON.parse((await through(avatar)).body).assets[0].name;
  assert.equal(await worn(), 'cap');
  // The user changes hats. Within minutes the tab still sees the cap, from disk; after them, the new hat.
  wearing = 'top hat';
  let asks = asked.length;
  assert.equal(await worn(), 'cap');
  assert.equal(asked.length, asks, 'answered from disk');
  ahead += 11 * 60 * 1000;
  assert.equal(await worn(), 'top hat');
  // Roblox out of reach or busy, minutes later: the last answer, not a failure.
  ahead += 11 * 60 * 1000;
  wearing = 'crown';
  const stale = relayStats().stale;
  try {
    for (down of ['unreachable', 'busy']) assert.equal(await worn(), 'top hat', down);
    assert.equal(relayStats().stale, stale + 2);
  } finally {
    down = undefined;
  }
  assert.equal(await worn(), 'crown');
  // A file on the CDN is named by its hash, so it is never asked twice.
  await through('https://tr.rbxcdn.com/hat.png');
  asks = asked.length;
  ahead += 30 * 24 * 60 * 60 * 1000;
  await through('https://tr.rbxcdn.com/hat.png');
  assert.equal(asked.length, asks, 'the file was asked again');
});

test("sent on by Roblox, the relay goes to another of Roblox's hosts and to no other", async () => {
  // As the asset API sends a file's request on to the CDN.
  moved = 'https://sc0.rbxcdn.com/file21';
  const answer = await through('https://assetdelivery.roblox.com/v1/asset?id=21');
  assert.equal(answer.status, 200);
  assert.equal(answer.body, 'bytes');
  assert.equal(asked.at(-1).url, 'https://sc0.rbxcdn.com/file21');
  for (const to of [
    'https://elsewhere.example/x',
    'http://127.0.0.1:8080/admin',
    'http://sc0.rbxcdn.com/plain',
  ]) {
    const before = asked.length;
    moved = to;
    const turned = await through('https://www.roblox.com/out?to=' + encodeURIComponent(to));
    assert.equal(turned.status, 502, to);
    assert.match(turned.headers['x-relay-error'], /not a Roblox host|not https/, to);
    assert.deepEqual(
      asked.slice(before).map((request) => request.url),
      ['https://www.roblox.com/out?to=' + encodeURIComponent(to)],
      'the relay went to ' + to,
    );
  }
});

test('sent elsewhere by Open Cloud, the relay does not go, so the key stays with Roblox', async () => {
  const said = [],
    error = console.error;
  console.error = (line) => said.push(line);
  process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key';
  try {
    const start = asked.length;
    // The anonymous request is refused as ever; the one with the key is sent on.
    const first = fetch;
    let count = 0;
    globalThis.fetch = (url, init) => {
      if (++count === 2) moved = 'https://elsewhere.example/keys';
      return first(url, init);
    };
    try {
      assert.equal((await through(anonymous(31))).body, refusal);
    } finally {
      globalThis.fetch = first;
    }
    const keyed = asked.slice(start).filter((request) => 'x-api-key' in request.headers);
    assert.deepEqual(
      keyed.map((request) => request.url),
      ['https://apis.roblox.com/asset-delivery-api/v1/assetId/31'],
      'the key went on to another host',
    );
    assert(
      asked.slice(start).every((request) => !request.url.includes('elsewhere.example')),
      'the relay went elsewhere',
    );
    assert.match(said[0], /HTTP 302/);
  } finally {
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
    console.error = error;
  }
});

test('a key with a character no key has is not sent, is said once, and stops nothing', async () => {
  const said = [],
    error = console.error;
  console.error = (line) => said.push(line);
  process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'secret\rpart';
  try {
    const start = asked.length;
    assert.equal((await through(anonymous(41))).body, refusal);
    assert.equal((await through(anonymous(42))).body, refusal);
    assert(
      asked.slice(start).every((request) => !('x-api-key' in request.headers)),
      'the key was sent',
    );
    assert.equal(said.length, 1, 'said once');
    assert.match(said[0], /ROBLOX_OPEN_CLOUD_API_KEY/);
    assert(!said[0].includes('secret'), 'the key was printed');
    // A key with a line break after it, as a file leaves one, is the key without it.
    process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key\n';
    assert.equal(
      JSON.parse((await through(anonymous(43))).body).location,
      'https://sc0.rbxcdn.com/abc?sig=1',
    );
    assert.equal(asked.at(-1).headers['x-api-key'], 'test-key');
  } finally {
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
    console.error = error;
  }
});

test('benchmark replay freezes expired responses and never contacts upstream on misses', async () => {
  const url = 'https://users.roblox.com/v1/users/42';
  const stored = await through(url);
  ahead += 86400000;
  const before = asked.length,
    misses = relayStats().replayMiss;
  process.env.RELAY_REPLAY = '1';
  try {
    assert.equal((await through(url)).body, stored.body);
    assert.equal((await through(url + '0')).status, 503);
    assert.equal((await through(url, {}, 'POST')).status, 503);
    assert.equal(asked.length, before);
    assert.equal(relayStats().replayMiss, misses + 2);
  } finally {
    delete process.env.RELAY_REPLAY;
  }
});

test('a malformed cache entry is a replay miss and is repaired by a normal fetch', async () => {
  const url = 'https://users.roblox.com/v1/users/949494';
  const file = join(cache, createHash('sha256').update(url).digest('hex'));
  const before = asked.length;
  writeFileSync(file, 'stale');
  process.env.RELAY_REPLAY = '1';
  try {
    for (const invalid of ['{', 'null', '{"status":200,"at":1,"headers":[42]}']) {
      writeFileSync(file + '.json', invalid);
      assert.equal((await through(url)).status, 503);
    }
    assert.equal(asked.length, before);
  } finally {
    delete process.env.RELAY_REPLAY;
  }
  assert.equal((await through(url)).body, 'bytes');
  assert.equal((await through(url)).body, 'bytes');
  assert.equal(asked.length, before + 1);
});

test('asset warmup repairs refusals, keeps complete captures and never opens replay to the network', async () => {
  const asset = anonymous(456);
  const thumbnail = 'https://thumbnails.roblox.com/v1/batch';
  const request = (id) =>
    JSON.stringify([
      {
        requestId: '0',
        targetId: id,
        type: 'GamePass',
        size: '150x150',
        format: 'png',
        isCircular: false,
      },
    ]);
  const post = (id) => through(thumbnail, {}, 'POST', request(id));
  const original = globalThis.fetch;
  let state = 'Pending';
  let calls = 0;
  globalThis.fetch = async (url, init) => {
    calls++;
    if (String(url) !== thumbnail) return original(url, init);
    return new Response(
      JSON.stringify({ data: [{ state, imageUrl: 'https://tr.rbxcdn.com/preview.png' }] }),
    );
  };
  try {
    assert.equal((await through(asset)).body, refusal);
    process.env.RELAY_WARM_ASSETS = '1';
    process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key';
    const { location } = JSON.parse((await through(asset)).body);
    assert(location);
    await through(location);
    ahead += 2 * 86400000;
    const complete = calls;
    assert.equal(JSON.parse((await through(asset)).body).location, location);
    assert.equal(calls, complete, 'preserve a complete asset regardless of locator age');
    for (const [url, method] of [
      ['https://users.roblox.com/v1/users/99', 'GET'],
      [asset, 'POST'],
      [thumbnail, 'POST'],
    ])
      assert.equal((await through(url, {}, method)).status, 503);
    assert.equal(calls, complete);
    await post(1);
    state = 'Completed';
    await post(2);
    await through('https://tr.rbxcdn.com/preview.png');
    const end = calls;
    process.env.RELAY_REPLAY = '1';
    assert.equal((await through(anonymous(457))).status, 503);
    assert.equal((await post(1)).status, 503);
    assert.equal((await post(3)).status, 503);
    assert.equal(JSON.parse((await post(2)).body).data[0].state, 'Completed');
    assert.equal(calls, end);
  } finally {
    globalThis.fetch = original;
    delete process.env.RELAY_WARM_ASSETS;
    delete process.env.RELAY_REPLAY;
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
  }
});

test('an archived asset inside HTTP 200 is a refusal, never a successful key upgrade', async () => {
  const original = globalThis.fetch;
  const archived = JSON.stringify({
    errors: [{ code: 403, customErrorCode: 22, message: 'Archived' }],
  });
  const before = relayStats();
  process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key';
  globalThis.fetch = (url, init) =>
    init.headers['x-api-key'] ? new Response(archived) : original(url, init);
  try {
    assert.equal((await through(anonymous(459))).body, archived);
    assert.equal(relayStats().upgraded, before.upgraded);
    assert.equal(relayStats().turnedDown, before.turnedDown);
    assert.equal((await through(anonymous(459))).body, archived);
    assert.equal(relayStats().fromDisk, before.fromDisk + 1);
  } finally {
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
    globalThis.fetch = original;
  }
});

test('the relay shares a rate-limited asset across readers and recovers it once', async (t) => {
  const before = relayStats();
  const seen = [];
  const asset = anonymous(901);
  t.mock.method(globalThis, 'fetch', async (url) => {
    seen.push(String(url));
    if (seen.length === 1)
      return new Response('{}', { status: 429, headers: { 'retry-after': '1' } });
    return Response.json({ location: 'https://sc0.rbxcdn.com/901' });
  });
  const start = performance.now();
  const replies = await Promise.all([through(asset), through(asset), through(asset)]);
  assert(performance.now() - start >= 990);
  assert.deepEqual(seen, [asset, asset]);
  for (const item of replies)
    assert.equal(JSON.parse(item.body).location, 'https://sc0.rbxcdn.com/901');
  const after = relayStats();
  assert.equal(after.upstream - before.upstream, 2);
  for (const [key, value] of Object.entries({
    joined: 2,
    throttled: 1,
    recovered: 1,
    retries: 1,
  })) {
    assert.equal(after.assets.delivery[key] - before.assets.delivery[key], value);
  }
});

test('a blocked redirect is final even for a retryable asset read', async (t) => {
  const network = t.mock.method(globalThis, 'fetch', async () =>
    Response.redirect('https://example.com/unsafe'),
  );
  assert.equal((await through('https://sc0.rbxcdn.com/redirect')).status, 502);
  assert.equal(network.mock.callCount(), 1);
});

test('a temporary Open Cloud error cannot save the anonymous refusal or trigger browser retries', async (t) => {
  process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key';
  t.after(() => {
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
  });
  const before = relayStats();
  const network = t.mock.method(globalThis, 'fetch', async (_, init) => {
    if (!init.headers['x-api-key']) return new Response(refusal);
    return Response.json({ errors: [{ code: 429 }] }, { headers: { 'retry-after': '120' } });
  });
  const asset = anonymous(902);
  const unavailable = await through(asset);
  assert.equal(unavailable.status, 429);
  assert.equal(unavailable.headers['retry-after'], '120');
  assert(!unavailable.headers['x-relay']);
  assert.match(unavailable.headers['x-relay-error'], /429/);
  assert(!JSON.stringify(unavailable).includes('test-key'));
  assert.equal(network.mock.callCount(), 2);
  assert.equal(relayStats().turnedDown, before.turnedDown);
  ahead += 121000;
  network.mock.restore();
  assert(JSON.parse((await through(asset)).body).location);
});

test('retry only known read-only batch payloads and keep replay offline', async (t) => {
  const batch = 'https://assetdelivery.roblox.com/v1/assets/batch';
  const thumbs = 'https://thumbnails.roblox.com/v1/batch';
  const texture = JSON.stringify([
    {
      requestId: '1',
      assetId: 912,
      doNotFallbackToBaselineRepresentation: true,
      contentRepresentationPriorityList: 'test',
    },
  ]);
  const thumb = JSON.stringify([
    {
      requestId: '0',
      targetId: 914,
      type: 'GamePass',
      size: '150x150',
      format: 'png',
      isCircular: false,
    },
  ]);
  const calls = new Map();
  t.mock.method(globalThis, 'fetch', async (url, { body }) => {
    const key = String(url) + String(body);
    const n = (calls.get(key) || 0) + 1;
    calls.set(key, n);
    return new Response('[]', { status: n === 1 ? 503 : 200 });
  });
  const post = (url, body) => through(url, {}, 'POST', body);
  for (const [url, body] of [
    [batch, 'bad'],
    [batch, '[]'],
    [thumbs, '{}'],
    ['https://apis.roblox.com/write', texture],
  ]) {
    assert.equal((await post(url, body)).status, 503);
    assert.equal(calls.get(url + body), 1);
  }
  for (const [url, body] of [
    [batch, texture],
    [thumbs, thumb],
  ]) {
    assert.equal((await post(url, body)).status, 200);
    assert.equal(calls.get(url + body), 2);
  }
  const before = relayStats().upstream;
  process.env.RELAY_REPLAY = '1';
  try {
    assert.equal((await post(batch, texture)).status, 503);
    assert.equal((await post(thumbs, thumb)).status, 503);
  } finally {
    delete process.env.RELAY_REPLAY;
  }
  assert.equal(relayStats().upstream, before);
});

test('only confirmed texture refusals are reused briefly for the same request', async (t) => {
  const batch = 'https://assetdelivery.roblox.com/v1/assets/batch';
  const ask = (id) =>
    through(
      batch,
      {},
      'POST',
      JSON.stringify([
        {
          requestId: '0',
          assetId: id,
          contentRepresentationPriorityList: 'pack',
          doNotFallbackToBaselineRepresentation: true,
        },
      ]),
    );
  let code = 403;
  const calls = t.mock.method(globalThis, 'fetch', async () =>
    Response.json([{ requestId: '0', errors: [{ code }] }]),
  );
  await ask(961);
  await ask(961);
  assert.equal(calls.mock.callCount(), 1);
  code = 406;
  await ask(962);
  await ask(962);
  assert.equal(calls.mock.callCount(), 3);
  ahead += 301000;
  assert.equal(JSON.parse((await ask(961)).body)[0].errors[0].code, 406);
  assert.equal(calls.mock.callCount(), 4);
});

test('a transient outage can reuse complete local data, never a missing file or a refusal', async (t) => {
  const location = 'https://sc0.rbxcdn.com/972-cached';
  let offline = false;
  const network = t.mock.method(globalThis, 'fetch', async (url) => {
    if (offline) return new Response('', { status: 429, headers: { 'retry-after': '120' } });
    if (String(url) === location) return new Response('retained');
    if (String(url) === anonymous(973)) return Response.json({ location: location + '-missing' });
    if (String(url) === anonymous(974)) return new Response(refusal);
    return Response.json({ location });
  });
  for (const target of [anonymous(972), location, anonymous(973), anonymous(974)])
    await through(target);
  ahead += 2 * 86400000;
  const before = relayStats();
  offline = true;
  assert.equal(JSON.parse((await through(anonymous(972))).body).location, location);
  assert.equal((await through(location)).body, 'retained');
  assert.equal((await through(anonymous(973))).status, 429);
  assert.equal((await through(anonymous(974))).status, 429);
  assert.equal(network.mock.callCount(), 5);
  assert.equal(relayStats().stale, before.stale + 1);
  assert.equal(relayStats().assets.delivery.throttled, before.assets.delivery.throttled + 1);
  ahead += 121000;
});

test('a name that cannot be resolved offline reuses complete local data', async (t) => {
  const codes = ['EAI_AGAIN', 'ENOTFOUND'];
  let offline;
  t.mock.method(globalThis, 'fetch', async (url) => {
    if (offline) throw new TypeError('fetch failed', { cause: { code: offline } });
    if (String(url).startsWith('https://sc0.rbxcdn.com/')) return new Response('retained');
    return Response.json({ location: 'https://sc0.rbxcdn.com/' + String(url).split('/').pop() });
  });
  for (const [index, code] of codes.entries()) {
    const target = anonymous(975 + index);
    const { location } = JSON.parse((await through(target)).body);
    await through(location);
    ahead += 2 * 86400000;
    offline = code;
    assert.equal((await through(target)).status, 200, code);
    assert.equal((await through(location)).body, 'retained', code);
    offline = undefined;
  }
});

test('missing and archived assets do not cause a second lookup with the key', async (t) => {
  process.env.ROBLOX_OPEN_CLOUD_API_KEY = 'test-key';
  t.after(() => {
    delete process.env.ROBLOX_OPEN_CLOUD_API_KEY;
  });
  const calls = t.mock.method(globalThis, 'fetch', async (url) =>
    Response.json({
      errors: [String(url) === anonymous(981) ? { code: 404 } : { code: 403, customErrorCode: 22 }],
    }),
  );
  for (const id of [981, 982]) {
    await through(anonymous(id));
    await through(anonymous(id));
  }
  assert.equal(calls.mock.callCount(), 2);
});

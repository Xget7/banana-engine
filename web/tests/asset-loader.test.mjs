import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { createAssetLoader } from '../asset-loader/service.mjs';

function fixture(options = {}) {
  let time = Date.UTC(2026, 11, 16);
  const clock = () => time;
  const load = createAssetLoader({
    now: clock,
    sleep: async (ms) => {
      const end = time + ms;
      await new Promise(setImmediate);
      time = Math.max(end, time);
    },
    random: () => 0,
    ...options,
  });
  return { clock, load };
}

function response(status, after, body = {}) {
  return {
    status,
    headers: after === undefined ? [] : [['retry-after', after]],
    body: Buffer.from(JSON.stringify(body)),
  };
}

test('retry intervals double with jitter and stop after three attempts', async () => {
  for (const random of [0, 0.5, 0.99]) {
    const { clock, load } = fixture({ random: () => random });
    const start = clock();
    const times = [];
    const ask = () => {
      times.push(clock() - start);
      return response(503);
    };
    await assert.rejects(load('one', ask), { status: 503 });
    const base = 500 + Math.floor(500 * random);
    assert.deepEqual(times, [0, base, 3 * base]);
    assert.equal(load.stats().exhausted, 1);
    assert.equal(load.stats().retries, 2);
    assert.equal((await load('one', () => response(200))).status, 200);
  }
});

test('one throttle pauses distinct requests, including ones already queued on that service', async () => {
  for (const embedded of [false, true]) {
    const { clock, load } = fixture();
    const start = clock();
    const times = [];
    const ask = () => {
      times.push(clock() - start);
      if (times.length !== 1) return response(200);
      return embedded
        ? response(200, new Date(start + 2000).toUTCString(), [{ errors: [{ code: 429 }] }])
        : response(429, '2');
    };
    await Promise.all([load('one', ask), load('two', ask), load('three', ask)]);
    assert.equal(times.length, 4);
    assert.equal(times[0], 0);
    assert(times[1] >= 2000);
    assert(times[2] - times[1] >= 100 && times[3] - times[2] >= 90);
    assert.equal(load.stats().throttled, 1);
    assert.equal(load.stats().recovered, 1);
  }
});

test('a long Retry-After is never shortened or slept through by a queued request', async () => {
  const { clock, load } = fixture();
  const start = clock();
  let attempts = 0;
  const ask = () => {
    attempts++;
    return response(429, '120');
  };
  await assert.rejects(load('one', ask), { status: 429, retryAfter: 120 });
  await assert.rejects(load('two', ask), { status: 429, retryAfter: 120 });
  assert.equal(clock(), start);
  assert.equal(attempts, 1);
});

test('retry temporary connection errors and API errors, keep CDN bytes opaque', async () => {
  const { load } = fixture();
  const busy = response(200, undefined, { errors: [{ code: 503 }] });
  let calls = 0;
  const result = await load('one', (signal) => {
    assert(!signal.aborted);
    if (++calls === 1) throw new TypeError('fetch failed', { cause: { code: 'ECONNRESET' } });
    return calls === 2 ? busy : response(200);
  });
  assert.equal(result.status, 200);
  assert.equal(calls, 3);
  const cdn = fixture({ binary: true }).load;
  assert.equal(await cdn('one', () => busy), busy);
  assert.equal(cdn.stats().attempts, 1);
});

test('permanent failures and policy errors are never retried', async () => {
  const { load } = fixture();
  for (const status of [400, 401, 403, 404, 410, 501]) {
    const result = response(status);
    assert.equal(await load('one', () => result), result);
  }
  await assert.rejects(
    load('one', () => {
      throw Error('blocked redirect');
    }),
    /blocked redirect/,
  );
  assert.equal(load.stats().retries, 0);
});

test('concurrent readers share the retry chain and at most four distinct requests run at once', async () => {
  const { load } = fixture({ spacing: 0 });
  const pending = Promise.withResolvers();
  let calls = 0;
  const ask = async () => {
    calls++;
    await pending.promise;
    return response(200);
  };
  const readers = Array.from({ length: 20 }, (_, i) => load(String(i % 10), ask));
  await new Promise(setImmediate);
  assert.equal(calls, 4);
  pending.resolve();
  await Promise.all(readers);
  assert.equal(calls, 10);
  assert.equal(load.stats().peak, 4);
  assert.equal(load.stats().joined, 10);
});

test('after throttling the service slowly returns to its normal rate', async () => {
  const { load } = fixture();
  let calls = 0;
  await load('one', () => response(++calls === 1 ? 429 : 200));
  assert.equal(load.stats().interval, 90);
  for (let index = 0; index < 150; index++) await load('another', () => response(200));
  assert.equal(load.stats().interval, 10);
  assert.equal(load.stats().peakPerSecond, 100);
  assert.equal(load.stats().pending, 0);
  assert.equal(load.stats().active, 0);
});

test('an exhausted CDN retry is shared and a future request starts clean', async () => {
  const { load } = fixture({ binary: true });
  const request = () => {
    throw new Error('network', { cause: { code: 'ETIMEDOUT' } });
  };
  const failed = await Promise.allSettled([load('one', request), load('one', request)]);
  for (const result of failed) assert.equal(result.reason.status, 502);
  assert.equal(load.stats().attempts, 3);
  assert.equal(load.stats().exhausted, 1);
  assert.equal((await load('one', () => response(200))).status, 200);
});

test('respect service waits within the request budget and discard malformed timing hints', async () => {
  for (const [hint, expected] of [
    ['30', 30000],
    ['later', 500],
    ['9'.repeat(400), 500],
  ]) {
    const { load, clock } = fixture();
    const start = clock();
    let calls = 0;
    await load('one', () => (++calls === 1 ? response(503, hint) : response(200)));
    assert.equal(clock() - start, expected);
  }
});

test('a retry ending in an embedded denial is not counted as a recovery', async () => {
  const { load } = fixture();
  let calls = 0;
  const denied = response(200, undefined, { errors: [{ code: 403 }] });
  assert.equal(await load('one', () => (++calls === 1 ? response(500) : denied)), denied);
  assert.equal(calls, 2);
  assert.equal(load.stats().recovered, 0);
});

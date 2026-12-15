// SIM=<absolute build directory> node --test web/tests/decode-pool.test.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { runInThisContext } from 'node:vm';
import { Worker } from 'node:worker_threads';
import { crc32, deflateSync } from 'node:zlib';
import '../decode-pool.js';

const here = fileURLToPath(new URL('../', import.meta.url));
const sim = process.env.SIM || here;
const block = new Uint8Array(4096);
const mock = () => ({ postMessage() {}, terminate() {} });
test('foreground, frame pressure, memory, blur and recovery', () => {
  const pool = new DecodePool(null, { spawn: mock, cores: 12, memory: 8 });
  assert.equal(pool.limit, 6);
  for (let n = 0; n < 20; n++) pool.frame(60);
  assert.equal(pool.limit, 2);
  for (let n = 0; n < 64; n++) pool.frame(16);
  assert.equal(pool.limit, 6);
  pool.focus(false);
  assert.equal(pool.limit, 1);
  const id = pool.start(1, block);
  assert(id);
  assert.equal(pool.start(1, block), 0);
  assert.equal(pool.start(1, block, true), 0xffffffff);
  assert.equal(pool.stats().deferred, 1);
  assert.equal(pool.stats().dispatched, 1);
  pool.focus(true);
  assert.equal(pool.limit, 6);
  assert.equal(pool.take(id), null);
  pool.cancel(id);
  assert.equal(pool.take(id), undefined);
  assert.equal(pool.inputBytes, 0);
  assert.equal(new DecodePool(null, { spawn: mock, cores: 12, memory: 2 }).capacity, 1);
  assert.equal(new DecodePool(null, { spawn: mock, cores: 2, memory: 8 }).start(1, block), 0);
  assert.equal(pool.start(1, new Uint8Array(4095)), 0);
  assert.equal(pool.start(1, new Uint8Array(4 * 1024 * 1024 + 1)), 0);
});
test('retained results count against capacity until read', () => {
  const w = mock(),
    pool = new DecodePool(null, { cores: 3, memory: 8, spawn: () => w });
  const id = pool.start(1, block);
  w.onmessage({ data: { id, start: 1, end: 2, bytes: block } });
  assert.equal(pool.start(1, block), 0);
  assert.equal(pool.outputBytes, block.length);
  assert.equal(pool.take(id), block);
  assert.equal(pool.outputBytes, 0);
  assert.equal(pool.take(id), undefined);
});
test('an idle worker releases its scratch heap, with no queued work discarded', async () => {
  const w = mock(),
    pool = new DecodePool(null, { cores: 3, memory: 8, spawn: () => w, idleMs: 8 });
  const id = pool.start(1, block);
  w.onmessage({ data: { id, start: 1, end: 2, bytes: block } });
  await delay(20);
  assert.equal(pool.stats().resident, 1);
  assert.equal(pool.take(id), block);
  await delay(20);
  assert.equal(pool.stats().resident, 0);
  assert.equal(pool.stats().workersUsed, 1);
});
test('worker failure, startup refusal, timeout and cancellation return to serial', async () => {
  const w = mock(),
    pool = new DecodePool(null, { cores: 4, memory: 4, spawn: () => w, timeout: 8 });
  const id = pool.start(1, block);
  w.onerror({ preventDefault() {} });
  assert.equal(pool.take(id), undefined);
  const timeout = pool.start(1, block);
  assert(timeout);
  await delay(30);
  assert.equal(pool.take(timeout), undefined);
  assert.equal(pool.stats().failedWorkers, 2);
  assert.equal(pool.stats().fallbacks, 2);
  assert.equal(pool.start(1, block), 0);
  const blocked = new DecodePool(null, {
    cores: 4,
    memory: 4,
    spawn() {
      throw Error('cannot start');
    },
  });
  assert.equal(blocked.start(2, block), 0);
});

// A real PNG, large enough to produce measurable work with no network.
function image() {
  const word = (n) => {
    const b = Buffer.alloc(4);
    b.writeUInt32BE(n);
    return b;
  };
  const chunk = (name, bytes) => {
    const data = Buffer.concat([Buffer.from(name), bytes]);
    return Buffer.concat([word(bytes.length), data, word(crc32(data))]);
  };
  const size = 1024;
  const header = Buffer.concat([word(size), word(size), Buffer.from([8, 6, 0, 0, 0])]);
  const rows = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++)
      rows.writeUInt32LE((0xff000000 | (y << 10) | x) >>> 0, y * (size * 4 + 1) + 1 + x * 4);
  return new Uint8Array(
    Buffer.concat([
      Buffer.from('89504e470d0a1a0a', 'hex'),
      chunk('IHDR', header),
      chunk('IDAT', deflateSync(rows)),
      chunk('IEND', Buffer.alloc(0)),
    ]),
  );
}

// Adapt Node's worker transport to the actual classic browser worker. Only
// the bootstrap is mocked: Rook, the codecs and both transfers run for real.
const bootstrap = `
 const {parentPort,workerData}=require('node:worker_threads');
 globalThis.self=globalThis;
 globalThis.location={href:'http://localhost/decode-worker.js'};
 globalThis.postMessage=(data,transfer)=>parentPort.postMessage(data,transfer);
 globalThis.importScripts=name=>require('node:vm').runInThisContext(require('node:fs').readFileSync(workerData.sim+'/'+name,'utf8'));
 require('node:vm').runInThisContext(require('node:fs').readFileSync(workerData.here+'/decode-worker.js','utf8'));
 parentPort.on('message',data=>globalThis.onmessage({data}));`;
test('two workers overlap and match the serial WASM codecs byte for byte', {
  timeout: 30000,
  skip: !process.env.SIM,
}, async (t) => {
  const mod = await WebAssembly.compile(readFileSync(join(sim, 'browser.wasm')));
  globalThis.self = globalThis;
  globalThis.location = { href: 'http://localhost/worker.js' };
  runInThisContext(readFileSync(join(sim, 'browser.js'), 'utf8'));
  const m = await Rook({
    instantiateWasm(imports, done) {
      const instance = new WebAssembly.Instance(mod, imports);
      done(instance, mod);
      return instance.exports;
    },
  });
  const workers = [];
  t.after(async () => {
    await Promise.all(workers.map((w) => w.terminate()));
  });
  const pool = new DecodePool(mod, {
    cores: 4,
    memory: 8,
    spawn() {
      const w = new Worker(bootstrap, { eval: true, workerData: { here, sim } });
      workers.push(w);
      const adapter = {
        postMessage: (...args) => w.postMessage(...args),
        terminate: () => w.terminate(),
      };
      w.on('message', (data) => adapter.onmessage({ data }));
      w.on('error', (error) => {
        console.error(error);
        adapter.onerror(error);
      });
      return adapter;
    },
  });
  const serial = (kind, bytes) => {
    const at = m._reserve(bytes.length) >>> 0;
    m.HEAPU8.set(bytes, at);
    const size = m._decode_asset(kind) >>> 0,
      ptr = m._ptr() >>> 0;
    assert(size > 0);
    return m.HEAPU8.slice(ptr, ptr + size);
  };
  async function pair(kind, input) {
    const expected = serial(kind, input);
    const ids = [pool.start(kind, input), pool.start(kind, input)];
    assert(ids.every(Boolean));
    for (const id of ids) {
      let got = pool.take(id);
      while (got === null) {
        await delay(1);
        got = pool.take(id);
      }
      assert(got && got.length === expected.length, 'a worker reply is missing');
      assert.equal(Buffer.compare(got, expected), 0);
    }
  }
  const png = image();
  await pair(2, png);
  await pair(3, png);
  const triangle = readFileSync(join(here, 'sample.mesh'), 'utf8').trim().split('\n').at(-1);
  const mesh = new TextEncoder().encode('version 1.00\n100\n' + (triangle + '\n').repeat(100));
  await pair(1, mesh);
  if (m._begin_load_frame) {
    const wav = Buffer.alloc(44 + 64);
    wav.write('RIFF');
    wav.writeUInt32LE(wav.length - 8, 4);
    wav.write('WAVEfmt ', 8);
    wav.writeUInt32LE(16, 16);
    wav.writeUInt16LE(1, 20);
    wav.writeUInt16LE(1, 22);
    wav.writeUInt32LE(8000, 24);
    wav.writeUInt32LE(16000, 28);
    wav.writeUInt16LE(2, 32);
    wav.writeUInt16LE(16, 34);
    wav.write('data', 36);
    wav.writeUInt32LE(64, 40);
    await pair(4, Uint8Array.from(wav));
    const recipe = new Uint8Array(png.length + 7);
    new DataView(recipe.buffer).setUint32(3, png.length, true);
    recipe.set(png, 7);
    await pair(6, recipe);
    // Model referents are fresh random IDs in each instance. The Rust
    // round-trip test checks identity within the tree and script sources.
    const model = new TextEncoder().encode(
      '<roblox version="4"><Item class="Model" referent="ABC"><Properties/></Item></roblox>',
    );
    const job = pool.start(5, model);
    let data = pool.take(job);
    while (data === null) {
      await delay(1);
      data = pool.take(job);
    }
    assert(data?.length > 0);
  }
  const id = pool.start(1, block);
  while (pool.take(id) === null) await delay(1);
  const stats = pool.stats();
  console.log(stats);
  assert.equal(stats.workersUsed, 2);
  assert.equal(stats.completed, m._begin_load_frame ? 11 : 6);
  assert.equal(stats.fallbacks, 1);
  assert.equal(stats.overlap, true);
  assert.equal(stats.active, 0);
  assert.equal(stats.failedWorkers, 0);
});

test('preparation reuses only exact inputs with the matching codec', async () => {
  const w = mock();
  const pool = new DecodePool(null, { spawn: () => w, cores: 3, memory: 4 });
  const reply = (id) => w.onmessage({ data: { id, bytes: block, start: 1, end: 2 } });
  w.postMessage = ({ id }) => {
    if (id) queueMicrotask(() => reply(id));
  };
  await pool.prepare([[1, block]]);
  assert.equal(pool.stats().prepared, 1);
  const changed = block.slice();
  changed[changed.length - 1]++;
  for (const [kind, bytes] of [
    [1, changed],
    [3, block],
  ]) {
    const id = pool.start(kind, bytes);
    assert.equal(pool.take(id), null);
    await delay(0);
    assert.equal(pool.take(id), block);
  }
  assert.equal(pool.take(pool.start(1, block)), block);
  assert.equal(pool.stats().preparedHits, 1);
  assert.equal(pool.stats().preparedBytes, 0);
  assert.equal(pool.outputBytes, 0);
  assert.equal(pool.stats().active, 0);
});
test('a stalled preparation releases every slot before play', async () => {
  const pool = new DecodePool(null, { spawn: mock, cores: 3, memory: 4 });
  await pool.prepare(
    [
      [1, block],
      [1, block],
    ],
    8,
  );
  assert.equal(pool.stats().active, 0);
  assert.equal(pool.inputBytes, 0);
  const id = pool.start(1, block);
  assert(id);
  pool.cancel(id);
});

// Opt-in, local single-server cache. No client writes files or chooses their
// paths. One publisher per process handles all tabs, in encounter order.
import '../pack-client.js';
import { createHash, randomUUID } from 'node:crypto';
import { mkdir, readdir, readFile, rename, stat, unlink, writeFile } from 'node:fs/promises';
import { isAbsolute, join } from 'node:path';
import { promisify } from 'node:util';
import { gzip } from 'node:zlib';

const { key, valid, format, maxBlock, maxEntries } = globalThis.RookPacks;
const compress = promisify(gzip);
const sha = (b) => createHash('sha256').update(b).digest('hex');
const quota = 768 * 1024 * 1024,
  maxIndex = 1024 * 1024;
const encoded = (index) => JSON.stringify({ index, checksum: sha(JSON.stringify(index)) });
const eligible = (b) =>
  b.length > 8 &&
  b.length <= maxBlock &&
  (b.subarray(0, 8).equals(Buffer.from('89504e470d0a1a0a', 'hex')) ||
    /^version [1-7]\./.test(b.toString('latin1', 0, 10)) ||
    b.toString('latin1', 0, 4) === 'OggS' ||
    b.toString('latin1', 0, 4) === 'DDS ' ||
    (b[0] === 255 && b[1] === 216 && b[2] === 255));

async function replace(file, data) {
  const tmp = file + '.' + randomUUID() + '.tmp';
  try {
    await writeFile(tmp, data, { flag: 'wx', mode: 0o600 });
    await rename(tmp, file);
  } finally {
    await unlink(tmp).catch(() => {});
  }
}
async function bounded(file, max) {
  if ((await stat(file)).size > max) throw Error('pack over limit');
  return readFile(file);
}

export async function openPacks(directory, worldBytes, { delay = 600, limit = quota } = {}) {
  if (!isAbsolute(directory)) throw Error('WORLD_PACKS requires an absolute directory');
  const world = sha(worldBytes),
    root = join(directory, format),
    file = join(root, world + '.json');
  await mkdir(root, { recursive: true, mode: 0o700 });
  const files = await readdir(root);
  if (files.length > 4096) throw Error('pack directory full');
  let used = 0;
  for (const name of files) used += (await stat(join(root, name))).size;
  const rows = new Map(),
    members = new Set(),
    seen = new Set(),
    invalid = new Set();
  const stats = {
    entries: 0,
    writes: 0,
    rawBytes: 0,
    storedBytes: 0,
    dropped: 0,
    failures: 0,
    pending: 0,
    servedBytes: 0,
  };
  const index = () => ({ format, world, entries: [...rows.values()] });
  try {
    const saved = JSON.parse(await bounded(file, maxIndex));
    if (!valid(saved.index, world) || sha(JSON.stringify(saved.index)) !== saved.checksum)
      throw Error();
    for (const row of saved.index.entries) {
      rows.set(row[0], row);
      members.add(row[1]);
    }
    stats.entries = rows.size;
  } catch (e) {
    if (e.code !== 'ENOENT') stats.failures++;
  }
  let current = [],
    size = 0,
    timer,
    tail = Promise.resolve();
  async function publish(batch) {
    // Keep one copy of byte-identical answers even under multiple paths.
    const chunks = [],
      offsets = new Map(),
      changes = [];
    let length = 0;
    for (const [name, data] of batch) {
      const id = sha(data);
      if (!offsets.has(id)) {
        offsets.set(id, length);
        chunks.push(data);
        length += data.length;
      }
      changes.push([name, offsets.get(id), data.length, id]);
    }
    const bytes = Buffer.concat(chunks),
      id = sha(bytes);
    const zipped = await compress(bytes, { level: 3 });
    const packed = zipped.length < bytes.length ? zipped : bytes;
    const dest = join(root, id + (packed === bytes ? '.raw' : '.gz'));
    const next = new Map(rows);
    for (const [name, ...meta] of changes) next.set(name, [name, id, ...meta]);
    const manifest = encoded({ format, world, entries: [...next.values()] });
    if (manifest.length > maxIndex || used + packed.length + manifest.length > limit)
      throw Error('pack quota');
    const existing = await bounded(dest, maxBlock).catch(() => null);
    if (!existing?.equals(packed)) {
      await replace(dest, packed);
      used += packed.length - (existing?.length || 0);
    }
    const old = await stat(file).catch(() => null);
    await replace(file, manifest);
    used += manifest.length - (old?.size || 0);
    for (const [name, ...meta] of changes) rows.set(name, [name, id, ...meta]);
    members.add(id);
    invalid.delete(id);
    stats.entries = rows.size;
    stats.writes++;
    stats.rawBytes += bytes.length;
    stats.storedBytes += packed.length;
  }
  function flush() {
    clearTimeout(timer);
    timer = null;
    if (!current.length) return tail;
    const batch = current;
    current = [];
    size = 0;
    stats.pending++;
    tail = tail
      .then(() => publish(batch))
      .catch(() => {
        stats.failures++;
      })
      .finally(() => {
        stats.pending--;
        for (const [name] of batch) seen.delete(name);
      });
    return tail;
  }
  function capture(req, answer) {
    const h = req.headers;
    if (
      h['x-world-pack'] !== world ||
      h['x-relay-method'] !== 'GET' ||
      answer.status !== 200 ||
      Object.keys(h).some((k) => /^x-relay-h-(?:authorization|cookie|range|x-api-key)$/i.test(k))
    )
      return;
    const name = key(h['x-relay-url']);
    if (!name || seen.has(name) || !eligible(answer.body)) return;
    const prior = rows.get(name);
    if (prior && !invalid.has(prior[1]) && h['x-pack-recheck'] !== prior[1]) return;
    if (size + answer.body.length > maxBlock) flush();
    if (stats.pending >= 4 || rows.size + seen.size >= maxEntries) {
      stats.dropped++;
      return;
    }
    current.push([name, answer.body]);
    size += answer.body.length;
    seen.add(name);
    if (!timer) timer = setTimeout(flush, delay);
  }
  async function route(req, res, path) {
    const prefix = 'packs/' + world + '/';
    if (req.method !== 'GET' || !path.startsWith(prefix)) return res.writeHead(404).end();
    const id = path.slice(prefix.length);
    res.setHeader('Cache-Control', 'private, no-store');
    res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');
    if (id === 'index') {
      res.setHeader('Content-Type', 'application/json');
      return res.end(JSON.stringify(index()));
    }
    if (!members.has(id)) return res.writeHead(404).end();
    try {
      const gz = await bounded(join(root, id + '.gz'), maxBlock).catch(() => null);
      const body = gz || (await bounded(join(root, id + '.raw'), maxBlock));
      if (gz) res.setHeader('Content-Encoding', 'gzip');
      res.setHeader('Content-Type', 'application/octet-stream');
      stats.servedBytes += body.length;
      res.end(body);
    } catch {
      invalid.add(id);
      stats.failures++;
      res.writeHead(404).end();
    }
  }
  return { world, capture, route, flush, index, stats, matches: (bytes) => sha(bytes) === world };
}

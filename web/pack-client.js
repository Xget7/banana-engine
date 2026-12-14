// Shared by the classic worker, the lab packer and its tests. The index contains
// only immutable CDN paths. Signed query strings, API answers and headers stay out.
(() => {
  const format = 'rook-cdn-binary-v1';
  const path = /^\/(?:v2\/)?sc[0-7]\/[a-f0-9]{32}$/;
  const hash = /^[a-f0-9]{64}$/;
  const maxBlock = 2 * 1024 * 1024,
    maxEntries = 4096;
  function key(target) {
    try {
      const u = new URL(target);
      if (
        u.origin === 'https://fts.rbxcdn.com' &&
        !u.username &&
        !u.password &&
        path.test(u.pathname)
      )
        return u.pathname;
    } catch {}
  }
  function valid(index, world) {
    if (
      !index ||
      index.format !== format ||
      index.world !== world ||
      !hash.test(world) ||
      !Array.isArray(index.entries) ||
      index.entries.length > maxEntries
    )
      return false;
    const seen = new Set();
    for (const row of index.entries) {
      if (!Array.isArray(row) || row.length !== 5) return false;
      const [name, block, offset, length, id] = row;
      if (
        !path.test(name) ||
        seen.has(name) ||
        !hash.test(block) ||
        !hash.test(id) ||
        !Number.isSafeInteger(offset) ||
        !Number.isSafeInteger(length) ||
        offset < 0 ||
        length < 1 ||
        offset + length > maxBlock
      )
        return false;
      seen.add(name);
    }
    return true;
  }
  async function digest(bytes) {
    const raw = await crypto.subtle.digest('SHA-256', bytes);
    return Array.from(new Uint8Array(raw), (v) => v.toString(16).padStart(2, '0')).join('');
  }
  function client(world, direct) {
    const stats = {
      entries: 0,
      hits: 0,
      misses: 0,
      failures: 0,
      indexFailures: 0,
      blockFailures: 0,
      evictedMisses: 0,
      blocks: 0,
      bytes: 0,
    };
    const table = new Map(),
      cache = new Map(),
      pending = new Map(),
      failed = new Set(),
      evicted = new Set();
    const root = 'packs/' + world + '/';
    // No game step waits for the index. A request that beats it uses the relay.
    const loaded = direct(root + 'index', { signal: AbortSignal.timeout(2000) })
      .then(async (r) => {
        if (!r.ok) throw Error();
        const index = await r.json();
        if (!valid(index, world)) throw Error();
        for (const [name, ...entry] of index.entries) table.set(name, entry);
        stats.entries = table.size;
      })
      .catch(() => {
        stats.failures++;
        stats.indexFailures++;
      });
    async function read(id) {
      const got = await direct(root + id, { signal: AbortSignal.timeout(3000) });
      if (!got.ok) throw Error();
      const data = new Uint8Array(await got.arrayBuffer());
      if (data.length > maxBlock || (await digest(data)) !== id) throw Error();
      stats.blocks++;
      stats.bytes += data.length;
      cache.set(id, data);
      if (cache.size > 8) {
        const oldest = cache.keys().next().value;
        evicted.add(oldest);
        cache.delete(oldest);
      }
      return data;
    }
    function block(id) {
      if (cache.has(id)) {
        const hit = cache.get(id);
        cache.delete(id);
        cache.set(id, hit);
        return hit;
      }
      // A late use of a single tiny asset should not redownload a whole block.
      if (evicted.has(id)) {
        stats.evictedMisses++;
        return null;
      }
      if (!pending.has(id)) {
        // Bound downloads even if many unrelated assets are requested together.
        if (pending.size >= 3) return null;
        pending.set(
          id,
          read(id).finally(() => pending.delete(id)),
        );
      }
      return pending.get(id);
    }
    async function fetch(url, init) {
      const h = init?.headers;
      if (
        url !== 'relay' ||
        init?.method !== 'POST' ||
        init.body != null ||
        h?.['x-relay-method'] !== 'GET'
      )
        return direct(url, init);
      const name = key(h['x-relay-url']);
      if (
        !name ||
        Object.keys(h).some((k) => /^x-relay-h-(?:authorization|cookie|range|x-api-key)$/i.test(k))
      )
        return direct(url, init);
      const entry = table.get(name);
      if (entry && !failed.has(entry[0])) {
        const [id, offset, length, sha] = entry;
        try {
          const data = await block(id);
          if (data) {
            const bytes = data.subarray(offset, offset + length);
            if (bytes.length !== length || (await digest(bytes)) !== sha) throw Error();
            stats.hits++;
            return new Response(bytes, {
              headers: { 'x-relay': '1', 'content-type': 'application/octet-stream' },
            });
          }
        } catch {
          stats.failures++;
          stats.blockFailures++;
          failed.add(id);
        }
      }
      stats.misses++;
      const headers = { ...h, 'x-world-pack': world };
      if (entry && failed.has(entry[0])) headers['x-pack-recheck'] = entry[0];
      return direct(url, { ...init, headers });
    }
    return { loaded, fetch, stats };
  }
  globalThis.RookPacks = { key, valid, client, format, maxBlock, maxEntries };
})();

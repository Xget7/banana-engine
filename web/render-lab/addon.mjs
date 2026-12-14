// Test-only origin. No local paths or recording endpoints on the live server.

import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { loadAddon } from '../server/addon.mjs';

const sha = (data) => createHash('sha256').update(data).digest('hex');
const MiB = 1024 * 1024;

export default async function lab({ world }) {
  const root = process.env.TAPE;
  const capture = process.env.CAPTURE === '1';
  const city =
    capture && process.env.CITY === '1'
      ? await loadAddon('../../player', import.meta.dirname, new Set(['bench', 'tape']), {
          manual: true,
          world,
        })
      : null;
  const { client, server, events } = city?.manifest ?? {};
  const scripts = new Set([...(client || []), ...(server || [])]);
  const entries = [];
  let bytes = 0;
  function route(req, res, { path, whole }) {
    if (scripts.has(path)) {
      const script = city.file(path);
      if (script) res.end(script);
      else res.writeHead(404).end();
      return true;
    }
    if (!path.startsWith('tape/')) return false;
    res.setHeader('Cache-Control', 'no-store');
    const id = path.slice(5);
    if (req.method === 'GET' && !capture && /^(manifest\.json|\d{1,5})$/.test(id)) {
      try {
        const data = readFileSync(join(root, id));
        if (id !== 'manifest.json') res.setHeader('Content-Encoding', 'gzip');
        res.end(data);
      } catch {
        res.writeHead(404).end();
      }
      return true;
    }
    if (
      !capture ||
      req.method !== 'POST' ||
      !Number(req.headers['content-length']) ||
      Number(req.headers['content-length']) > 128 * MiB ||
      bytes > 3072 * MiB ||
      entries.length > 10000
    ) {
      res.writeHead(413).end();
      return true;
    }
    whole((data) => {
      try {
        if (id === 'finish') {
          const meta = JSON.parse(data);
          if (meta.frames !== entries.length) throw Error('incomplete tape');
          const manifest = { ...meta, version: 1, world: sha(readFileSync(world)), entries };
          writeFileSync(join(root, 'manifest.json'), JSON.stringify(manifest), {
            flag: 'wx',
            mode: 0o600,
          });
        } else {
          if (id !== String(entries.length)) throw Error('packet out of order');
          const zipped = gzipSync(data, { level: 1 });
          writeFileSync(join(root, id), zipped, { flag: 'wx', mode: 0o600 });
          entries.push([sha(data), data.length, zipped.length]);
          bytes += zipped.length;
        }
        res.end('ok');
      } catch (e) {
        res.writeHead(500).end(e.message);
      }
    });
    return true;
  }
  return {
    pages: { bench: 'bench.html' },
    files: ['capture.js', 'replay.js', 'passes.js', 'throughput.js', 'preload.js', 'failures.js'],
    route,
    server,
    client,
    events,
    close: city?.close,
  };
}

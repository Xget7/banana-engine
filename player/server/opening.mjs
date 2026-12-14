import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

// Build-time capture only. No public route can replace the opening frame.
export function opening(world, manual) {
  const folder = process.env.OPENING_DIR || '../out/clearview/opening';
  const source = [
    'browser.js',
    'browser.wasm.gz',
    'draw_bg.wasm',
    'worker.js',
    'bare.luau',
    world,
    ...['spawn', 'items', 'models', 'planner', 'crew-motion', 'arrival'].map((name) =>
      fileURLToPath(new URL('../' + name + '.luau', import.meta.url)),
    ),
  ].filter(existsSync);
  const stamp = () => source.map((f) => statSync(f).mtimeMs).join(',');
  const signature = stamp();
  const key = createHash('sha256');
  for (const f of source) key.update(readFileSync(f));
  const path = join(folder, key.digest('hex') + '.gz');
  return (req, res, whole) => {
    if (req.method === 'POST' && !manual && process.env.BAKE_OPENING === '1') {
      whole((data) => {
        if (data.length < 100 || data.length > 128 * 1024 * 1024 || signature !== stamp()) {
          res.writeHead(400).end();
          return;
        }
        mkdirSync(folder, { recursive: true });
        const tmp = path + '.' + process.pid;
        writeFileSync(tmp, gzipSync(data, { level: 2 }));
        renameSync(tmp, path);
        res.end('ok');
      });
    } else if (
      req.method === 'GET' &&
      !process.env.SIM &&
      existsSync(path) &&
      signature === stamp()
    ) {
      res.writeHead(200, {
        'cache-control': 'no-store',
        'content-type': 'application/octet-stream',
        'content-encoding': 'gzip',
      });
      res.end(readFileSync(path));
    } else res.writeHead(204).end();
  };
}

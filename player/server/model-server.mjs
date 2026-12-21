import { execFile } from 'node:child_process';
import { randomInt } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

// Local imports go through the same Rust decoder as published assets.
// Bytes live in memory only, and the synthetic delivery URL never leaves this process.
// The installed Rook simulation recognizes these classes but has no solver for them.
const inactive = [
  'UniversalConstraint',
  'PlaneConstraint',
  'RigidConstraint',
  'LineForce',
  'TorsionSpringConstraint',
  'AnimationConstraint',
];
const files = new Map();
const shots = new Map(
  ['tree', 'bench', 'lights', 'path'].map((kind, i) => [
    8900000000000001 + i,
    new URL('../plan-shots/' + kind + '.png', import.meta.url),
  ]),
);
const limit = 32 * 1024 * 1024;
const prefix = 'https://rbxcdn.com/local-model/';
const inspector =
  process.env.MODEL_INSPECT ||
  fileURLToPath(new URL('../model-inspect/target/debug/model-inspect', import.meta.url));
let busy = false;
export function inspect(req, reply) {
  if (req.method !== 'POST' || req.headers['content-type'] !== 'application/octet-stream')
    return reply(400, { error: 'Select a model file.' });
  if (busy) return reply(429, { error: 'An inspection is in progress. Try again shortly.' });
  const n = Number(req.headers['content-length']);
  if (!Number.isInteger(n) || n < 1 || n > limit)
    return reply(413, { error: 'Choose a nonempty model up to 32 MiB.' });
  const parts = [];
  req.on('data', (b) => parts.push(b));
  req.on('end', () => {
    if (busy) return reply(429, { error: 'Inspector busy.' });
    busy = true;
    const bytes = Buffer.concat(parts);
    const child = execFile(
      inspector,
      [],
      { timeout: 20000, maxBuffer: 2 ** 21 },
      (err, out, stderr) => {
        busy = false;
        if (err)
          return reply(422, { error: stderr.slice(0, 400) || 'Model could not be decoded.' });
        try {
          const report = JSON.parse(out);
          if (!report.count || report.roots.some(([c]) => c === 'Workspace' || c === 'DataModel'))
            return reply(422, {
              error: 'Expected a model with instances, not a place or empty file.',
            });
          const id = 8000000000000000 + randomInt(2 ** 47);
          while (files.size >= 4) files.delete(files.keys().next().value);
          files.set(id, bytes);
          setTimeout(() => files.delete(id), 300000).unref();
          const inactiveConstraints = inactive.filter((name) => report.classes[name]);
          reply(200, { ...report, id, inactiveConstraints });
        } catch {
          return reply(422, { error: 'Invalid inspection report.' });
        }
      },
    );
    child.stdin.on('error', () => {});
    child.stdin.end(bytes);
  });
}
export function modelResponse(req, res) {
  const url = req.headers['x-relay-url'] || '';
  const match = url.match(/^https:\/\/assetdelivery\.roblox\.com\/v2\/assetId\/(8\d{15})$/);
  if (!match && !url.startsWith(prefix)) return false;
  const id = Number(match ? match[1] : url.slice(prefix.length));
  let bytes = files.get(id);
  if (shots.has(id)) {
    try {
      bytes = readFileSync(shots.get(id));
    } catch {
      res.writeHead(404, { 'x-relay': '1' }).end();
      return true;
    }
  }
  res.writeHead(bytes ? 200 : 404, {
    'x-relay': '1',
    'cache-control': 'no-store',
    'content-type': 'application/octet-stream',
  });
  res.end(
    !bytes
      ? ''
      : match
        ? JSON.stringify({ locations: [{ assetFormat: 'source', location: prefix + id }] })
        : bytes,
  );
  return true;
}

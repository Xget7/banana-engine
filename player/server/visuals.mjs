import { existsSync, readFileSync } from 'node:fs';

const clips = ['wave', 'run', 'jump', 'dance', 'sparks', 'portal', 'rain', 'fireflies'];
const posters = [...clips, 'tree', 'bench', 'lights', 'path'];
const media = new Map();
for (const name of [...clips.map((k) => k + '.webm'), ...posters.map((k) => k + '.webp')])
  media.set('visuals/' + name, new URL('../../out/visuals/' + name, import.meta.url));

export function visuals(req, res, path, json) {
  if (path === 'visuals') {
    json(
      200,
      [...media.keys()].filter((key) => existsSync(media.get(key))),
    );
    return true;
  }
  const file = media.get(path);
  if (!file) return false;
  if (!['GET', 'HEAD'].includes(req.method)) {
    res.writeHead(405, { Allow: 'GET, HEAD' }).end();
    return true;
  }
  let bytes;
  try {
    bytes = readFileSync(file);
  } catch {
    res.writeHead(404).end();
    return true;
  }
  const headers = {
    'Content-Type': path.endsWith('.webm') ? 'video/webm' : 'image/webp',
    'Cache-Control': 'private, max-age=300',
    'Accept-Ranges': 'bytes',
  };
  const range = req.headers.range?.match(/^bytes=(\d+)-(\d*)$/);
  if (range) {
    const start = Number(range[1]),
      end = range[2] ? Math.min(Number(range[2]), bytes.length - 1) : bytes.length - 1;
    if (start > end) {
      res.writeHead(416, { 'Content-Range': 'bytes */' + bytes.length }).end();
      return true;
    }
    headers['Content-Range'] = 'bytes ' + start + '-' + end + '/' + bytes.length;
    bytes = bytes.subarray(start, end + 1);
  }
  res.writeHead(range ? 206 : 200, { ...headers, 'Content-Length': bytes.length });
  res.end(req.method === 'HEAD' ? undefined : bytes);
  return true;
}

import { readFileSync } from 'node:fs';

export const work = 8000000000000001;
const file = 'https://rbxcdn.com/local-model/' + work;
const content = [
  ['GET', /^https:\/\/assetdelivery\.roblox\.com\/v2\/assetId\/\d+(?:\/version\/\d+)?$/],
  ['POST', /^https:\/\/assetdelivery\.roblox\.com\/v1\/assets\/batch$/],
  ['POST', /^https:\/\/thumbnails\.roblox\.com\/v1\/batch$/],
  ['GET', /^https:\/\/(?:[\w-]+\.)*rbxcdn\.com\//],
  ['GET', /^https:\/\/avatar\.roblox\.com\/v[\d.]+\/users\/\d+\/avatar$/],
];
export const readable = (method, url) =>
  content.some(([verb, address]) => verb === method && address.test(url));

export function deliver(model, url, answer) {
  const headers = { 'x-relay': '1', 'content-type': 'application/octet-stream' };
  if (model && url === file)
    Promise.resolve()
      .then(model)
      .then(
        (bytes) => answer(bytes ? 200 : 404, headers, bytes),
        () => answer(503, headers),
      );
  else if (model && url === 'https://assetdelivery.roblox.com/v2/assetId/' + work)
    answer(
      200,
      headers,
      JSON.stringify({ locations: [{ assetFormat: 'source', location: file }] }),
    );
  else return false;
  return true;
}

export default () => {
  const { PHOTO_SHOTS: shots, PHOTO_MODEL: model } = process.env;
  return {
    styles: ['photo.css'],
    page: ['page.js'],
    route(req, res, { path }) {
      const answer = (status, headers, body) => res.writeHead(status, headers).end(body);
      if (path === 'shots') answer(200, { 'content-type': 'application/json' }, shots);
      else if (path === 'stage.luau')
        answer(
          200,
          { 'content-type': 'text/plain' },
          `local work = ${model ? work : 'nil'}\n` +
            readFileSync(new URL('stage.luau', import.meta.url), 'utf8'),
        );
      else if (path === 'relay') {
        const url = req.headers['x-relay-url'] || '';
        if (deliver(model && (() => readFileSync(model)), url, answer)) return true;
        if (readable(req.headers['x-relay-method'] || 'GET', url)) return false;
        answer(403, { 'x-relay-error': 'not content' });
      } else if (['sync', 'perf', 'result', 'shot'].includes(path.split('/')[0])) answer(404);
      else return false;
      return true;
    },
  };
};

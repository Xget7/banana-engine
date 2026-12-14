// Loaded before the lab server by a test (`node --import ./roblox-standin.preload.mjs run.mjs play --serve`):
// Open Cloud is played by the stand-in inside the server's own process, so the server runs the code it always
// runs and no key, real or not, reaches Roblox. Requests for Roblox's other hosts (the relay's, for the avatar
// and the place's content) go out as they always do.
// The stand-in has one place, 777 in universe 55: the lab's baseplate. Each Open Cloud request is written to the
// error output as a line of JSON after `[stand-in]`, for the test to read.
// STANDIN_LOST_AFTER: after this many uploads, an upload's answer is lost on the way (the gateway's 502),
// though the stand-in took the file.
// A Luau task that asks for the place's id gets it. Any other gets what the JSON file STANDIN_LUAU names says
// (`{results, logs}` or `{error, logs}`), since the stand-in has no engine to run a script in.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { standIn } from './roblox-standin.mjs';

const luau = (script, { placeId }) =>
  script.trim() === 'return game.PlaceId'
    ? { results: [+placeId] }
    : process.env.STANDIN_LUAU
      ? JSON.parse(readFileSync(process.env.STANDIN_LUAU, 'utf8'))
      : { results: [] };
const roblox = standIn({
  luau,
  places: {
    777: { universe: 55, bytes: readFileSync(new URL('../baseplate.rbxlx', import.meta.url)) },
  },
});
// A task or an upload is done the first time it is asked after: how a client waits is what opencloud.test.mjs tests.
roblox.slow = 0;
let uploads = 0;
const real = globalThis.fetch;
globalThis.fetch = async (url, init = {}) => {
  const { hostname, pathname, search } = new URL(url);
  const played = hostname === 'apis.roblox.com' || search === '?sig=stand-in';
  if (!played) return real(url, init);
  let answer = await roblox.fetch(url, init);
  if (init.method === 'PATCH' && ++uploads > Number(process.env.STANDIN_LOST_AFTER ?? Infinity))
    answer = new Response('', { status: 502 });
  const { headers, body } = roblox.asked.at(-1);
  const file =
    body instanceof FormData ? Buffer.from(await body.get('fileContent').arrayBuffer()) : undefined;
  process.stderr.write(
    '[stand-in] ' +
      JSON.stringify({
        method: init.method || 'GET',
        host: hostname,
        path: pathname,
        status: answer.status,
        keyed: 'x-api-key' in headers,
        ...(file && {
          request: JSON.parse(body.get('request')),
          sha256: createHash('sha256').update(file).digest('hex'),
        }),
      }) +
      '\n',
  );
  return answer;
};

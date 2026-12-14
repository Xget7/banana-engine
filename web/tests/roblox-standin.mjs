// Roblox's Open Cloud played by a stand-in, for tests: no request leaves this machine.
// It answers as Roblox's reference says (create.roblox.com/docs/cloud/reference, the features/assets, features/places
// and features/luau-execution pages as read on 2026-12-13) and, without a key, as apis.roblox.com itself answered
// that day: the eight routes below exist there, and a route the reference doesn't list is a 404.
// What a test can't learn from it: whether a real key is let in, and what a real place's upload does on Roblox.
import { createHash } from 'node:crypto';

export const scopes = {
  asset: 'legacy-asset:manage',
  save: 'universe-places:write',
  publish: 'universe:publish',
  run: 'universe.place.luau-execution-session:write',
  read: 'universe.place.luau-execution-session:read',
};
const every = Object.values(scopes);
const json = (status, body, headers = {}) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json', ...headers },
  });
// The gateway's own refusals, as it worded them without a key.
const gateway = (status, message) => json(status, { errors: [{ code: 0, message }] });
const placeFile = (bytes) => bytes.subarray(0, 7).toString('latin1') === '<roblox';

/**
 * A Roblox with one key, the places given (`{[placeId]: {universe, bytes}}`) and other assets (`{[assetId]: bytes}`).
 * `luau(script, place)` answers a task: `{results, logs}` or `{error: {code, message}, logs}`.
 * Knobs a test turns: `granted` (the key's permissions), `busy` (how many of the next requests are a 429),
 * `slow` (how many times a task or an upload is still running when asked), `moved` (where Open Cloud sends its
 * next request on to) and `detour` (where the CDN sends its next one).
 */
export function standIn({
  key = 'test-key',
  places = {},
  assets = {},
  luau = () => ({ results: [] }),
} = {}) {
  const world = {
    key,
    granted: new Set(every),
    busy: 0,
    slow: 1,
    asked: [],
    places: new Map(
      Object.entries(places).map(([id, { universe, bytes }]) => [
        String(id),
        { universe: String(universe), versions: [{ bytes: Buffer.from(bytes), published: true }] },
      ]),
    ),
    assets: new Map(Object.entries(assets).map(([id, bytes]) => [String(id), Buffer.from(bytes)])),
    operations: new Map(),
    tasks: new Map(),
    files: new Map(),
  };
  // Where the bytes are: a link to the CDN, good for anyone who has it.
  const locate = (bytes) => {
    const name = createHash('sha256').update(bytes).digest('hex').slice(0, 32);
    world.files.set(name, bytes);
    return 'https://sc0.rbxcdn.com/' + name + '?sig=stand-in';
  };
  const allowed = (headers, scope, missing) => {
    if (!headers['x-api-key']) return missing;
    if (headers['x-api-key'] !== world.key) return gateway(401, 'Invalid API Key');
    if (![].concat(scope).some((one) => world.granted.has(one)))
      return gateway(403, 'Insufficient scope');
  };
  const noKey = {
    cloud: gateway(401, 'Missing API Key Header'),
    assets: gateway(403, 'Invalid authentication data provided'),
  };
  const newVersion = (place, bytes, published) => {
    place.versions.push({ bytes, published });
    return place.versions.length;
  };

  async function answer(url, { method = 'GET', headers = {}, body } = {}) {
    const { hostname, pathname, searchParams } = new URL(url);
    const sent = (to) => new Response(null, { status: 307, headers: { location: to } });
    if (hostname.endsWith('rbxcdn.com')) {
      if (world.detour) {
        const to = world.detour;
        world.detour = undefined;
        return sent(to);
      }
      const bytes = world.files.get(pathname.slice(1));
      return bytes ? new Response(bytes, { status: 200 }) : new Response('', { status: 403 });
    }
    if (hostname !== 'apis.roblox.com') throw new TypeError('fetch failed');
    if (world.busy > 0) {
      world.busy--;
      return gateway(429, 'Too Many Requests');
    }
    if (world.moved) {
      const to = world.moved;
      world.moved = undefined;
      return sent(to);
    }
    let m;
    // Asset delivery: where an asset's bytes are, a place's too (a place's id is its asset id).
    m =
      method === 'GET' &&
      pathname.match(/^\/asset-delivery-api\/v1\/assetId\/(\d+)(?:\/version\/(\d+))?$/);
    if (m) {
      const refused = allowed(headers, scopes.asset, noKey.assets);
      if (refused) return refused;
      const place = world.places.get(m[1]);
      const bytes = place
        ? (m[2] ? place.versions[m[2] - 1] : place.versions.at(-1))?.bytes
        : world.assets.get(m[1]);
      // What the reference lists for an asset this key may not have.
      if (!bytes) return gateway(401, 'Authorization has been denied for this request.');
      return json(200, {
        location: locate(bytes),
        requestId: 'stand-in',
        isArchived: false,
        assetTypeId: place ? 9 : 4,
      });
    }
    // A place's new version, the way the publishing guide sends it: two form fields, never a JSON body.
    m = method === 'PATCH' && pathname.match(/^\/assets\/v1\/assets\/(\d+)$/);
    if (m) {
      if (!headers['x-api-key']) return noKey.assets;
      if (!(body instanceof FormData))
        return new Response('', {
          status: headers['content-type'] === 'application/json' ? 404 : 415,
        });
      let request;
      try {
        request = JSON.parse(body.get('request'));
      } catch {
        return json(400, { code: 'INVALID_ARGUMENT', message: 'Failed to parse the request.' });
      }
      const refused = allowed(
        headers,
        request.published ? scopes.publish : scopes.save,
        noKey.assets,
      );
      if (refused) return refused;
      const place = world.places.get(m[1]),
        file = body.get('fileContent');
      const operationId = crypto.randomUUID();
      const done = (result) => {
        world.operations.set(operationId, { left: world.slow, result });
        return json(200, { path: 'operations/' + operationId, operationId, done: false });
      };
      if (!place || String(request.assetId) !== m[1] || request.assetType !== 'Place')
        return json(400, { code: 'INVALID_ARGUMENT', message: 'Invalid asset.' });
      const bytes = Buffer.from(await file.arrayBuffer());
      const typed = file.type === 'application/xml' || file.type === 'application/octet-stream';
      // The upload is taken, then checked: a file that is no place fails the operation, not the request.
      if (!typed || !placeFile(bytes))
        return done({ error: { code: 'INVALID_ARGUMENT', message: 'Failed to parse the file.' } });
      const revision = newVersion(place, bytes, Boolean(request.published));
      return done({
        response: {
          path: 'assets/' + m[1],
          revisionId: String(revision),
          assetId: m[1],
          assetType: 'Place',
          isPublished: Boolean(request.published),
        },
      });
    }
    m = method === 'GET' && pathname.match(/^\/assets\/v1\/operations\/([\w-]+)$/);
    if (m) {
      const refused = allowed(headers, [scopes.save, scopes.publish], noKey.assets);
      if (refused) return refused;
      const operation = world.operations.get(m[1]);
      if (!operation) return json(404, { code: 'NOT_FOUND', message: 'Operation not found.' });
      const path = 'operations/' + m[1];
      if (operation.left-- > 0) return json(200, { path, operationId: m[1], done: false });
      return json(200, { path, operationId: m[1], done: true, ...operation.result });
    }
    // The older route (Beta), which Roblox's own place-ci-cd-demo still uses: the file is the body.
    m = method === 'POST' && pathname.match(/^\/universes\/v1\/(\d+)\/places\/(\d+)\/versions$/);
    if (m) {
      const refused = allowed(headers, scopes.save, noKey.cloud);
      if (refused) return refused;
      const place = world.places.get(m[2]),
        type = searchParams.get('versionType');
      if (!place || place.universe !== m[1])
        return json(409, { code: 'Conflict', message: 'Place not part of the universe.' });
      const bytes = Buffer.from(body ?? '');
      if (!['Saved', 'Published'].includes(type) || !placeFile(bytes))
        return json(400, {
          code: 'InvalidArgument',
          message: 'Invalid request / Invalid file content.',
        });
      return json(200, { versionNumber: newVersion(place, bytes, type === 'Published') });
    }
    // A Luau task: made here, read back by the path it was given.
    m =
      method === 'POST' &&
      pathname.match(
        /^\/cloud\/v2\/universes\/(\d+)\/places\/(\d+)(?:\/versions\/(\d+))?\/luau-execution-session-tasks$/,
      );
    if (m) {
      const refused = allowed(headers, scopes.run, noKey.cloud);
      if (refused) return refused;
      const place = world.places.get(m[2]);
      if (!place || place.universe !== m[1] || m[3] > place.versions.length)
        return json(404, { code: 'NOT_FOUND', message: 'Place not found.' });
      let asked;
      try {
        asked = JSON.parse(body);
      } catch {}
      if (typeof asked?.script !== 'string')
        return json(400, { code: 'INVALID_ARGUMENT', message: 'script is required.' });
      const version = m[3] || place.versions.length;
      const path = `universes/${m[1]}/places/${m[2]}/versions/${version}/luau-execution-sessions/${crypto.randomUUID()}/tasks/${crypto.randomUUID()}`;
      const task = {
        path,
        createTime: new Date().toISOString(),
        user: '1',
        state: 'QUEUED',
        script: asked.script,
        ...(asked.timeout && { timeout: asked.timeout }),
      };
      world.tasks.set(path, {
        task,
        left: world.slow,
        outcome: luau(asked.script, {
          placeId: m[2],
          version: +version,
          bytes: place.versions[version - 1].bytes,
        }),
      });
      return json(200, task);
    }
    m =
      method === 'GET' &&
      pathname.match(
        /^\/cloud\/v2\/(universes\/\d+\/places\/\d+\/versions\/\d+\/luau-execution-sessions\/[\w-]+\/tasks\/[\w-]+)(\/logs)?$/,
      );
    if (m) {
      const refused = allowed(headers, [scopes.run, scopes.read], noKey.cloud);
      if (refused) return refused;
      const held = world.tasks.get(m[1]);
      if (!held) return json(404, { code: 'NOT_FOUND', message: 'Task not found.' });
      const { task, outcome } = held;
      if (m[2]) {
        // Two messages a page, so a reader has to turn pages.
        const all = outcome.logs || [],
          from = +(searchParams.get('pageToken') || 0),
          size = Math.min(+(searchParams.get('maxPageSize') || 10000), 2);
        const messages = all.slice(from, from + size);
        return json(200, {
          luauExecutionSessionTaskLogs: [
            { path: m[1] + '/logs/' + from, messages, structuredMessages: [] },
          ],
          ...(from + size < all.length && { nextPageToken: String(from + size) }),
        });
      }
      if (held.left-- > 0) task.state = 'PROCESSING';
      else if (outcome.error) Object.assign(task, { state: 'FAILED', error: outcome.error });
      else Object.assign(task, { state: 'COMPLETE', output: { results: outcome.results || [] } });
      // The BASIC view, the default, leaves the script out.
      const { script, ...basic } = task;
      return json(200, searchParams.get('view') === 'FULL' ? task : basic);
    }
    return gateway(404, '');
  }
  world.fetch = async (url, init = {}) => {
    const headers = Object.fromEntries(
      Object.entries(init.headers || {}).map(([name, value]) => [name.toLowerCase(), value]),
    );
    const ask = (to) => {
      world.asked.push({ url: String(to), method: init.method || 'GET', headers, body: init.body });
      return answer(String(to), { ...init, headers });
    };
    let response = await ask(url);
    // As `fetch` does unless it is told otherwise: sent elsewhere, it goes there, and takes the request's headers
    // along, a key among them (Node 26 does, to another origin too; it leaves out only `authorization` and `cookie`).
    const elsewhere = () =>
      response.status >= 300 && response.status < 400 && response.headers.has('location');
    if (elsewhere() && init.redirect === 'error') throw new TypeError('fetch failed');
    for (let hops = 0; elsewhere() && (init.redirect ?? 'follow') === 'follow'; hops++) {
      if (hops === 20) throw new TypeError('fetch failed');
      response = await ask(new URL(response.headers.get('location'), url));
    }
    return response;
  };
  return world;
}

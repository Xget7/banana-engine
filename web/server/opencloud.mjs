// Roblox Open Cloud, the parts a place's sync needs: an asset's or a place's bytes, a place's new version, and a
// script run on Roblox's own servers. Each call is the one Roblox's reference gives (create.roblox.com/docs/cloud,
// read 2026-12-13); the route, the permission it needs and its limit a minute are beside it below.
// The key is sent to apis.roblox.com and nowhere else: the bytes themselves come from Roblox's CDN without it.
// This runs on a server. A page never holds the key.
import { gunzipSync } from 'node:zlib';

const host = 'https://apis.roblox.com';
export const roblox = (name) => /(^|\.)(roblox\.com|rbxcdn\.com)$/.test(name);

/**
 * Roblox said no, could not be reached, or sent something that makes no sense. `status` is its HTTP status,
 * `scope` the permission the call needs. `unknown` is true when a request that changes things failed in a way
 * that leaves open whether Roblox made the change: it must not be read as a refusal, nor sent again unseen.
 */
export class OpenCloudError extends Error {
  constructor(message, { status, scope, unknown } = {}) {
    super(message);
    this.name = 'OpenCloudError';
    this.status = status;
    this.scope = scope;
    if (unknown) this.unknown = true;
  }
}

/** This machine's Open Cloud key, from ROBLOX_OPEN_CLOUD_API_KEY, without the spaces or line break a file leaves around it. */
export const machineKey = () => (process.env.ROBLOX_OPEN_CLOUD_API_KEY || '').trim();
/** Whether a key can go in a request's header: printable characters and no space. `fetch` names a header's value when it cannot send it. */
export const sendable = (key) => /^[\x21-\x7e]+$/.test(key);

/**
 * `rbxl` for a binary place file, `rbxlx` for an XML one, nothing for anything else.
 * A place file starts as one and ends as one, whichever kind it is: a file cut short is none.
 * It is not read through. Whether its inside holds together is Roblox's to say when it takes it.
 */
export function placeFormat(bytes) {
  const start = Buffer.from(bytes.subarray(0, 64)).toString('latin1'),
    end = Buffer.from(bytes.subarray(-32)).toString('latin1');
  if (!/<\/roblox>\s*$/.test(end)) return;
  if (start.startsWith('<roblox!\x89\xff\r\n\x1a\n')) return 'rbxl';
  // An XML file may open with a byte-order mark and spaces.
  if (/^(\xef\xbb\xbf)?\s*<roblox[\s>]/.test(start)) return 'rbxlx';
}
const contentType = { rbxl: 'application/octet-stream', rbxlx: 'application/xml' };
// What Roblox said was wrong, from any of the three shapes its errors take.
const said = (body) => {
  try {
    const json = JSON.parse(body);
    return String(json.message || json.errors?.[0]?.message || json.error?.message || '');
  } catch {
    return '';
  }
};
const why = {
  401: (scope) =>
    `The key is missing, wrong or expired, or it may not do this: it needs ${scope}, and its owner needs access to what is asked for.`,
  403: (scope) =>
    `The key lacks a permission this needs (${scope}), its owner has no access to this place, or the key is limited to other IP addresses.`,
  404: () => 'Roblox knows no such place or task under these ids.',
  429: () => 'Roblox is asked too often.',
};

/**
 * A client for one key. `wait(ms)` is how it waits between tries, so a test doesn't.
 * Every call rejects with an `OpenCloudError` that says what Roblox answered and, for a refusal, the permission the key needs.
 */
export function openCloud({
  key,
  wait = (ms) => new Promise((done) => setTimeout(done, ms)),
  agent = 'Mozilla/5.0 (compatible; place-sync)',
}) {
  if (!key) throw new OpenCloudError('This machine has no Open Cloud key.');
  if (!sendable(key))
    throw new OpenCloudError(
      'The Open Cloud key holds a character no key has (a space or a line break, as a rule): it is not sent.',
    );
  // No message of this client's holds the key, whatever `fetch` or Roblox put in theirs.
  const fail = (message, details) =>
    new OpenCloudError(message.replaceAll(key, '(the key)'), details);

  // One request to Open Cloud. A busy Roblox (429) took nothing in, so it is asked again: after a second, then
  // twice as long each time, as the reference says. A failure on the way is tried again only for a request that
  // changes nothing (`safe`): a save whose answer was lost may have been made.
  // Sent on to another address (a redirect), it does not go: `fetch` would take the key along, to any host.
  async function call(
    path,
    { method = 'GET', scope, headers = {}, body, safe = method === 'GET' } = {},
  ) {
    let answer, text, failed;
    for (let attempt = 0, delay = 1000; ; attempt++, delay *= 2) {
      failed = undefined;
      try {
        answer = await fetch(host + path, {
          method,
          headers: { 'x-api-key': key, 'user-agent': agent, ...headers },
          body,
          redirect: 'manual',
          signal: AbortSignal.timeout(120000),
        });
        text = await answer.text();
      } catch (e) {
        failed = e;
      }
      const again = failed ? safe : answer.status === 429 || (safe && answer.status >= 500);
      if (!again || attempt === 4) break;
      const told = Number(answer?.headers.get('retry-after'));
      await wait(told > 0 ? Math.min(told, 60) * 1000 : delay);
    }
    // A request that changes things and got no answer, or the gateway's failure for one, may have been carried out.
    if (failed)
      throw fail(
        `Roblox could not be reached (${method} ${path}): ${failed.name === 'TimeoutError' ? 'no answer in time' : failed.cause?.code || failed.cause?.message || failed.message}.`,
        { unknown: !safe },
      );
    if (!answer.ok) {
      const reason = said(text),
        hint =
          answer.status < 400
            ? 'It sent the request on to another address, where the key does not go.'
            : why[answer.status]?.(scope);
      throw fail(
        `Roblox answered HTTP ${answer.status}${reason && ': ' + reason} (${method} ${path}).${hint ? ' ' + hint : ''}`,
        { status: answer.status, scope, unknown: !safe && answer.status >= 500 },
      );
    }
    try {
      return JSON.parse(text);
    } catch {
      throw fail(`Roblox's answer is not JSON (${method} ${path}).`, {
        status: answer.status,
        unknown: !safe,
      });
    }
  }

  /**
   * Where an asset's bytes are: a link to Roblox's CDN that works for a while.
   * `GET /asset-delivery-api/v1/assetId/{assetId}[/version/{n}]`, permission `legacy-asset:manage`, 1000 a minute.
   */
  async function assetLocation(assetId, version) {
    const path = `/asset-delivery-api/v1/assetId/${Number(assetId)}${version ? '/version/' + Number(version) : ''}`;
    const { location } = await call(path, { scope: 'legacy-asset:manage' });
    if (!location) throw new OpenCloudError(`Roblox gave no location for asset ${assetId}.`);
    return location;
  }

  /**
   * An asset's bytes, without the key. The link, and any address it sends on to, is followed only to one of
   * Roblox's hosts over https.
   */
  async function asset(assetId, version) {
    let url = new URL(await assetLocation(assetId, version)),
      answer;
    for (let hops = 0; ; hops++) {
      if (url.protocol !== 'https:' || !roblox(url.hostname))
        throw new OpenCloudError(
          `Asset ${assetId} is said to be at ${url.origin}, which is not one of Roblox's hosts over https.`,
        );
      // The reference: ask for gzip and unpack what comes gzipped.
      try {
        answer = await fetch(url, {
          headers: { 'user-agent': agent, 'accept-encoding': 'gzip' },
          redirect: 'manual',
          signal: AbortSignal.timeout(120000),
        });
      } catch (e) {
        throw new OpenCloudError(
          `Roblox's CDN could not be reached for asset ${assetId}: ${e.cause?.message || e.message}`,
        );
      }
      const on = answer.status >= 300 && answer.status < 400 && answer.headers.get('location');
      if (!on) break;
      if (hops === 5)
        throw new OpenCloudError(
          `Asset ${assetId} is sent on from address to address without end.`,
        );
      url = new URL(on, url);
    }
    if (!answer.ok)
      throw new OpenCloudError(
        `Roblox's CDN answered HTTP ${answer.status} for asset ${assetId}.`,
        { status: answer.status },
      );
    const bytes = Buffer.from(await answer.arrayBuffer());
    // `fetch` unpacks an answer that says it is gzipped. One that doesn't say so starts with gzip's two bytes.
    return bytes[0] === 0x1f && bytes[1] === 0x8b ? gunzipSync(bytes) : bytes;
  }

  /** A place's file as Roblox has it now, or at a version: a place's id is its asset id. */
  async function place(placeId, version) {
    const bytes = await asset(placeId, version),
      format = placeFormat(bytes);
    if (!format)
      throw new OpenCloudError(
        `What Roblox sent for place ${placeId} is not a place file (${bytes.length} bytes).`,
      );
    return { bytes, format };
  }

  /**
   * A new version of a place from a place file; `publish` makes it the one players get.
   * The route the publishing guide gives (`via: 'assets'`): `PATCH /assets/v1/assets/{placeId}` as a form with the
   * fields `request` and `fileContent`, permission `universe:publish` to publish or `universe-places:write` to save,
   * 120 a minute; then `GET /assets/v1/operations/{id}` until it is done, 300 a minute.
   * The older route, which Roblox's own place-ci-cd-demo uses (`via: 'versions'`):
   * `POST /universes/v1/{universeId}/places/{placeId}/versions?versionType=`, permission `universe-places:write`, 30 a minute.
   * Resolves to `{version, published}`.
   */
  async function save({ placeId, universeId, bytes, publish = false, via = 'assets' }) {
    const format = placeFormat(bytes);
    if (!format) throw new OpenCloudError('This is not a place file: it is not sent.');
    placeId = Number(placeId);
    // Once the file is out, a failure that is not Roblox's own "no" leaves open whether the place has its new version.
    const inDoubt = (e, sent) =>
      e instanceof OpenCloudError && (e.unknown || sent)
        ? new OpenCloudError(
            `${e.message} The place may or may not have its new version: look at its versions on Roblox before saving again.`,
            { status: e.status, scope: e.scope, unknown: true },
          )
        : e;
    if (via === 'versions') {
      if (!universeId)
        throw new OpenCloudError('The older route needs the universe the place is in.');
      const { versionNumber } = await call(
        `/universes/v1/${Number(universeId)}/places/${placeId}/versions?versionType=${publish ? 'Published' : 'Saved'}`,
        {
          method: 'POST',
          scope: 'universe-places:write',
          headers: { 'content-type': contentType[format] },
          body: bytes,
        },
      ).catch((e) => {
        throw inDoubt(e);
      });
      return { version: Number(versionNumber), published: publish };
    }
    const form = new FormData();
    // Text and a file, each its own field: a JSON body is turned away (415, or a 404 with nothing in it).
    form.set(
      'request',
      JSON.stringify({ assetId: placeId, assetType: 'Place', published: publish }),
    );
    form.set('fileContent', new Blob([bytes], { type: contentType[format] }), 'place.' + format);
    const scope = publish ? 'universe:publish' : 'universe-places:write';
    let operation,
      sent = false;
    try {
      operation = await call(`/assets/v1/assets/${placeId}`, {
        method: 'PATCH',
        scope,
        body: form,
      });
      sent = true;
      if (!/^operations\/[\w-]+$/.test(operation.path))
        throw new OpenCloudError('Roblox took the file but named no operation to watch.');
      // The reference's pattern for an operation: a second, then twice as long, until it is done.
      for (let delay = 1000, total = 0; !operation.done; delay = Math.min(delay * 2, 8000)) {
        if (total >= 180000)
          throw new OpenCloudError(
            `Roblox has not finished the upload after ${total / 1000} s (${operation.path}).`,
          );
        await wait(delay);
        total += delay;
        operation = await call('/assets/v1/' + operation.path, { scope });
      }
    } catch (e) {
      throw inDoubt(e, sent);
    }
    if (operation.error)
      throw new OpenCloudError(
        `Roblox rejected the place file: ${operation.error.code || ''} ${operation.error.message || ''}`.trim(),
      );
    return {
      version: Number(operation.response?.revisionId),
      published: Boolean(operation.response?.isPublished),
    };
  }

  /**
   * Runs a script in a place on Roblox's servers and waits for it: `{state, results, error, logs, path, version}`.
   * `results` is what the script returned, as JSON; `logs` what it printed, a line a print.
   * There, physics does not run and the place's own scripts do not start. What the script changes in the place is
   * gone when it ends, unless it saves the place itself (`AssetService:SavePlaceAsync`); what it writes to data
   * stores stays. A script sent here can change the experience.
   * `POST /cloud/v2/universes/{u}/places/{p}[/versions/{v}]/luau-execution-session-tasks`, permission
   * `universe.place.luau-execution-session:write`, 5 a minute; the task is read back by the path it comes with, 200 a minute,
   * and its logs under `/logs`, 45 a minute. A script may take 5 minutes at most.
   */
  async function run({ universeId, placeId, version, script, timeoutSeconds }) {
    const scope = 'universe.place.luau-execution-session:write';
    const made = await call(
      `/cloud/v2/universes/${Number(universeId)}/places/${Number(placeId)}${version ? '/versions/' + Number(version) : ''}/luau-execution-session-tasks`,
      {
        method: 'POST',
        scope,
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ script, ...(timeoutSeconds && { timeout: timeoutSeconds + 's' }) }),
      },
    );
    // The path is where the task is read from: it must be a task's, under the place asked for.
    const path = String(made.path),
      at = path.match(
        /^universes\/\d+\/places\/\d+\/versions\/(\d+)\/luau-execution-sessions\/[\w-]+\/tasks\/[\w-]+$/,
      );
    if (!at) throw new OpenCloudError('Roblox made the task but gave no task path to read it by.');
    // Its own time and a minute in the queue.
    const limit = ((timeoutSeconds || 300) + 60) * 1000;
    let task = made;
    for (let total = 0; task.state === 'QUEUED' || task.state === 'PROCESSING'; ) {
      if (total >= limit)
        throw new OpenCloudError(
          `The task is still ${task.state} after ${total / 1000} s (${path}).`,
        );
      await wait(2000);
      total += 2000;
      task = await call('/cloud/v2/' + path, { scope });
    }
    const logs = [];
    for (let page = ''; ; ) {
      const got = await call(
        `/cloud/v2/${path}/logs?view=FLAT&maxPageSize=10000${page && '&pageToken=' + encodeURIComponent(page)}`,
        { scope },
      );
      for (const chunk of got.luauExecutionSessionTaskLogs || [])
        logs.push(...(chunk.messages || []));
      page = got.nextPageToken;
      if (!page) break;
    }
    return {
      state: task.state,
      results: task.output?.results || [],
      error: task.error,
      logs,
      path,
      version: Number(at[1]),
    };
  }

  return { assetLocation, asset, place, save, run };
}

const numbered = (name) => (/^\d+$/.test(process.env[name] || '') ? process.env[name] : undefined);
/** The place this machine's sync is for, and its universe: ROBLOX_PLACE_ID and ROBLOX_UNIVERSE_ID. */
export const target = () => ({
  placeId: numbered('ROBLOX_PLACE_ID'),
  universeId: numbered('ROBLOX_UNIVERSE_ID'),
});

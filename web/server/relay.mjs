// Web requests forwarded to Roblox's hosts, since a page can't call them itself (no CORS) and
//   must never hold a credential. Only Roblox's hosts are reachable, and answers to GET are kept on disk.
// The Open Cloud key, if this machine has one, is read from ROBLOX_OPEN_CLOUD_API_KEY here and goes
// to Roblox's Open Cloud host only: the tab never sees it.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { AssetUnavailable, createAssetLoader } from '../asset-loader/service.mjs';
import { machineKey, roblox, sendable } from './opencloud.mjs';

const kept = resolve(process.env.RELAY_CACHE || '../out/relay-cache');
// A key that cannot go in a header is not this machine's key: said once, and never shown.
let unusable;
const key = () => {
  const found = machineKey();
  if (!found || sendable(found)) return found;
  if (unusable !== found) {
    unusable = found;
    console.error(
      '[relay] ROBLOX_OPEN_CLOUD_API_KEY holds a character no key has (a space or a line break, as a rule): it is not used.',
    );
  }
  return '';
};
// Which key an answer was given with, without keeping the key: a few digits of its hash, or nothing for none.
const keyed = () => key() && createHash('sha256').update(key()).digest('hex').slice(0, 8);
// Rook's anonymous asset request, and the Open Cloud one its key upgrade makes for a refused asset.
const anonymous = /^https:\/\/assetdelivery\.roblox\.com\/v2\/assetId\/(\d+(?:\/version\/\d+)?)$/;
const openCloud = 'https://apis.roblox.com/asset-delivery-api/v1/assetId/';
// Not the upstream's to pass on: the body here is already decoded and whole.
const dropped = new Set([
  'content-encoding',
  'content-length',
  'transfer-encoding',
  'connection',
  'set-cookie',
  'keep-alive',
]);

const assetTtl = 24 * 60 * 60 * 1000;
// What Roblox's API says of a user (who they are, what their avatar wears) changes when they change it:
// an answer stands for minutes, so a new look on Roblox is the look in the tab at the next load.
const apiTtl = 10 * 60 * 1000;
const cdn = (host) => /(^|\.)rbxcdn\.com$/.test(host);
// How long Roblox's refusal of an asset stands: long enough that a place's refused files cost one
// trip each per session, short enough that an asset made public shows up the same day. With a key
// it stands for minutes, so a key given its missing permission works without a wait.
const refusalTtl = () => (key() ? 5 * 60 * 1000 : 60 * 60 * 1000);
// Roblox's CDN names a file by its hash and signs the link in the query, so the path alone names the bytes.
const fileFor = (url) =>
  join(
    kept,
    createHash('sha256')
      .update(cdn(url.hostname) ? url.origin + url.pathname : url.href)
      .digest('hex'),
  );
function batchFile(url, body) {
  return join(
    kept,
    createHash('sha256')
      .update('POST ' + url.href + '\n')
      .update(body)
      .digest('hex'),
  );
}

function thumbnailFile(url, method, body) {
  if (
    method !== 'POST' ||
    url.href !== 'https://thumbnails.roblox.com/v1/batch' ||
    body.length > 2048
  )
    return;
  try {
    const batch = JSON.parse(body);
    if (!Array.isArray(batch) || batch.length !== 1) return;
    const item = batch[0];
    if (
      item?.requestId !== '0' ||
      !Number.isSafeInteger(item.targetId) ||
      item.targetId <= 0 ||
      typeof item.type !== 'string' ||
      typeof item.size !== 'string' ||
      item.format !== 'png' ||
      typeof item.isCircular !== 'boolean' ||
      Object.keys(item).length !== 6
    )
      return;
    return batchFile(url, body);
  } catch {
    return;
  }
}

function textureBatch(url, method, body) {
  if (
    method !== 'POST' ||
    url.href !== 'https://assetdelivery.roblox.com/v1/assets/batch' ||
    body.length > 8192
  )
    return false;
  try {
    const items = JSON.parse(body);
    return (
      Array.isArray(items) &&
      items.length > 0 &&
      items.length <= 8 &&
      items.every(
        (item) =>
          Number.isSafeInteger(item?.assetId) &&
          item.assetId > 0 &&
          typeof item.requestId === 'string' &&
          /^[0-7]$/.test(item.requestId) &&
          typeof item.contentRepresentationPriorityList === 'string' &&
          item.doNotFallbackToBaselineRepresentation === true &&
          (item.version === undefined || Number.isSafeInteger(item.version)) &&
          Object.keys(item).length === (item.version === undefined ? 4 : 5),
      )
    );
  } catch {
    return false;
  }
}

function refusedBatch(answer) {
  if (![200, 403, 404, 410].includes(answer.status)) return false;
  try {
    const items = JSON.parse(answer.body);
    return (
      Array.isArray(items) &&
      items.length > 0 &&
      items.every(
        (item) =>
          !item?.location &&
          Array.isArray(item?.errors) &&
          item.errors.length > 0 &&
          item.errors.every((error) => [403, 404, 410].includes(error?.code)),
      )
    );
  } catch {
    return false;
  }
}

function thumbnailLocation(body) {
  try {
    const response = JSON.parse(body);
    if (!response || typeof response !== 'object' || Array.isArray(response)) return;
    const data = response.data;
    if (Array.isArray(data) && data.length === 1 && data[0]?.state === 'Completed')
      return data[0].imageUrl;
  } catch {}
}

function cdnFile(location) {
  if (typeof location !== 'string' || !URL.canParse(location)) return;
  const url = new URL(location);
  if (url.protocol === 'https:' && cdn(url.hostname)) return fileFor(url);
}

/** Where an asset delivery answer says the bytes are: the legacy API's `locations`, Open Cloud's `location`. */
function located(body) {
  try {
    const json = JSON.parse(body);
    return (
      json.location ||
      (json.locations?.find((l) => l.assetFormat === 'source') || json.locations?.[0])?.location
    );
  } catch {}
}

/** Whether an asset delivery answer is Roblox saying no (a 200 with `errors` in it, as a rule), not asking to wait or failing. */
function refused(answer, permissionOnly = false) {
  const temporary = (code) => code === 408 || code === 429 || code >= 500;
  if (temporary(answer.status)) return false;
  try {
    const data = JSON.parse(answer.body);
    return (
      Array.isArray(data?.errors) &&
      data.errors.length > 0 &&
      data.errors.every(
        (e) =>
          Number.isInteger(e?.code) &&
          !temporary(e.code) &&
          (!permissionOnly || ([401, 403, 409].includes(e.code) && e.customErrorCode !== 22)),
      )
    );
  } catch {
    return false;
  }
}

// A partial write or obsolete cache entry is a miss, including during replay.
function cachedMetadata(file) {
  if (!existsSync(file)) return;
  try {
    const meta = JSON.parse(readFileSync(file + '.json', 'utf8'));
    if (
      !Number.isInteger(meta?.status) ||
      meta.status < 200 ||
      meta.status > 599 ||
      !Number.isFinite(meta.at) ||
      !Array.isArray(meta.headers) ||
      !meta.headers.every(
        (pair) =>
          Array.isArray(pair) && pair.length === 2 && pair.every((v) => typeof v === 'string'),
      )
    )
      return;
    return meta;
  } catch {
    return;
  }
}

function cachedAnswer(file) {
  const meta = cachedMetadata(file);
  if (!meta) return;
  try {
    return { ...meta, body: readFileSync(file) };
  } catch {
    return;
  }
}

// The CDN files only a signed-in player's token has led to: they are answered and never kept.
const personal = new Set();
const delivery = createAssetLoader();
const cloud = createAssetLoader();
const thumbnails = createAssetLoader();
const files = createAssetLoader({ binary: true, spacing: 5 });

const stats = {
  upstream: 0,
  replayMiss: 0,
  bodyBytes: 0,
  forwarded: 0,
  fromDisk: 0,
  refused: 0,
  upgraded: 0,
  turnedDown: 0,
  stale: 0,
};
export const relayStats = () => ({
  ...stats,
  assets: {
    delivery: delivery.stats(),
    cloud: cloud.stats(),
    thumbnails: thumbnails.stats(),
    cdn: files.stats(),
  },
});
// Open Cloud said no to a request made with the key: counted, and said once for each reason, never with the key.
const told = new Set();
function turnedDown(answer) {
  stats.turnedDown++;
  let why = 'HTTP ' + answer.status;
  try {
    const json = JSON.parse(answer.body);
    why += ' ' + String(json.message || json.errors?.[0]?.message || '').slice(0, 200);
  } catch {}
  if (told.has(why)) return;
  told.add(why);
  console.error(
    '[relay] Roblox turned down a request made with the Open Cloud key (' +
      why.trim() +
      '). The key needs the legacy-asset:manage permission.',
  );
}

/**
 * One request to Roblox, and its answer. Sent on to another address (a redirect), it goes there only when that is
 * one of Roblox's hosts over https: `fetch` alone would go to any host, this machine's own among them.
 * A request made with the key or a player's token is not sent on at all, since that would go along: its answer is
 * the redirect.
 */
async function ask(url, method, headers, body, signal = AbortSignal.timeout(60000)) {
  for (let hops = 0; ; hops++) {
    stats.upstream++;
    const answer = await fetch(url, {
      method,
      headers,
      body: body.length ? body : undefined,
      redirect: 'manual',
      signal,
    });
    const on = answer.status >= 300 && answer.status < 400 && answer.headers.get('location');
    if (!on || 'x-api-key' in headers || 'authorization' in headers) {
      const kept = [...answer.headers].filter(([name]) => !dropped.has(name));
      return {
        status: answer.status,
        headers: kept,
        body: Buffer.from(await answer.arrayBuffer()),
      };
    }
    await answer.body?.cancel();
    if (hops === 5) throw Error('sent on from address to address without end');
    url = new URL(on, url);
    if (url.protocol !== 'https:')
      throw Error('sent on to an address that is not https: ' + url.origin);
    if (!roblox(url.hostname)) throw Error('sent on to what is not a Roblox host: ' + url.hostname);
    // As a browser does: after a 303, or a POST's 301 or 302, the new address is asked with GET and no body.
    if (
      answer.status === 303 ||
      (method === 'POST' && (answer.status === 301 || answer.status === 302))
    ) {
      method = 'GET';
      body = Buffer.alloc(0);
    }
  }
}

function load(loader, url, method, headers, body) {
  if (!loader) return ask(url, method, headers, body);
  const identity = createHash('sha256')
    .update(JSON.stringify([url.href, method, Object.entries(headers).sort()]))
    .update(body)
    .digest('hex');
  return loader(identity, (signal) => ask(url, method, headers, body, signal));
}

/**
 * Forward one request (its target and headers in `x-relay-*`) and answer as the far host did. `signedIn` gives the
 * token of the player who is asking, if they signed in and let it read assets: what it opens is theirs, so it is
 * answered and never kept.
 */
export async function relay(req, res, body, capture, signedIn) {
  // The reason goes in a header: what does not fit one is left out of it.
  const fail = (status, why, retryAfter) => {
    stats.refused++;
    res
      .writeHead(status, {
        ...(retryAfter && { 'retry-after': String(retryAfter) }),
        'x-relay-error': String(why)
          .replace(/[^\x20-\x7e]/g, '?')
          .slice(0, 300),
      })
      .end();
  };
  let url;
  try {
    url = new URL(req.headers['x-relay-url']);
  } catch {
    return fail(400, 'no target');
  }
  if (url.protocol !== 'https:' || !roblox(url.hostname))
    return fail(403, 'not a Roblox host: ' + url.hostname);
  const method = (req.headers['x-relay-method'] || 'GET').toUpperCase();
  const headers = { 'user-agent': 'Mozilla/5.0 (compatible; asset-relay)' };
  for (const [name, value] of Object.entries(req.headers))
    if (name.startsWith('x-relay-h-')) headers[name.slice(10)] = value;
  // The tab holds no credential, so one in its request is a bug: drop it.
  delete headers['x-api-key'];
  delete headers.cookie;
  delete headers.authorization;
  // Benchmark mode replays captured answers without refreshing them.
  // Never fall through to the network on a miss or an uncached verb.
  const replay = process.env.RELAY_REPLAY === '1';
  const warm = !replay && process.env.RELAY_WARM_ASSETS === '1';
  const preview = thumbnailFile(url, method, body);
  const thumbnail = (warm || replay) && preview;
  const texture = !warm && !replay && textureBatch(url, method, body);
  const cacheable = method === 'GET' || Boolean(thumbnail) || texture;
  const file = thumbnail || (texture ? batchFile(url, body) : fileFor(url));
  const send = (answer, keep = true) => {
    stats.bodyBytes += answer.body.length;
    res
      .writeHead(answer.status, {
        ...Object.fromEntries(answer.headers),
        'x-relay': '1',
        'content-type': 'application/octet-stream',
      })
      .end(answer.body);
    if (keep && cacheable && !body.length && capture) capture(req, answer);
  };
  const asset = method === 'GET' && !body.length && url.href.match(anonymous);
  const saved = cacheable && cachedAnswer(file);
  // Asked for only once an asset is refused, since finding whose request this is costs a lookup.
  let asked;
  const token = () => (asked ??= Promise.resolve(signedIn?.()).catch(() => {}));
  let fallback = false;
  if (saved) {
    // A file on the CDN is named by its hash: it stands for good.
    // An asset's stored answer stands for a day, and only while the file it points at is here too
    // (its signed link has gone stale by then, but the file is read from disk by its path).
    // A refusal stands for a while (`refusalTtl`), and only while this machine has the key it was given with.
    // Any other answer is the API's about something that changes: it stands for minutes (`apiTtl`).
    const age = Date.now() - saved.at;
    let stands = warm || cdn(url.hostname) || age < apiTtl;
    if (texture) stands = age < 5 * 60000 && refusedBatch(saved);
    if (!replay && (asset || thumbnail)) {
      const target = cdnFile(asset ? located(saved.body) : thumbnailLocation(saved.body));
      const complete = target && saved.status === 200 && cachedMetadata(target)?.status === 200;
      fallback = complete && (saved.keyed || '') === keyed();
      stands = target
        ? complete && (warm || age < assetTtl)
        : asset &&
          refused(saved) &&
          age < refusalTtl() &&
          (saved.keyed || '') === keyed() &&
          (replay || !(await token()));
    }
    if (stands || replay) {
      stats.fromDisk++;
      return send(saved);
    }
  }
  const fillable = thumbnail || (method === 'GET' && !body.length && (asset || cdn(url.hostname)));
  if (replay || (warm && !fillable)) {
    stats.replayMiss++;
    return fail(503, 'not in replay cache');
  }
  // Roblox can't be reached, or is busy: what the API said last stands, rather than nothing.
  const late = saved && !asset && !texture && !thumbnail && !cdn(url.hostname);
  try {
    const loader = preview
      ? thumbnails
      : asset || texture
        ? delivery
        : method === 'GET' && !body.length && cdn(url.hostname)
          ? files
          : undefined;
    let answer = await load(loader, url, method, headers, body);
    if (late && (answer.status === 429 || answer.status >= 500)) {
      stats.stale++;
      return send(saved);
    }
    const denied =
      asset &&
      !located(answer.body) &&
      (answer.status === 200 ? refused(answer, true) : [401, 403, 409].includes(answer.status));
    const theirToken = denied && (await token());
    if (theirToken) {
      const theirs = await load(
        cloud,
        new URL(openCloud + asset[1]),
        'GET',
        { ...headers, authorization: 'Bearer ' + theirToken },
        Buffer.alloc(0),
      );
      if (theirs.status === 200 && located(theirs.body)) {
        stats.upgraded++;
        personal.add(cdnFile(located(theirs.body)));
        return send(theirs, false);
      }
    }
    // A refusal has no location. With a key here, ask Open Cloud as Rook does with a key of its own.
    if (denied && key()) {
      const upgraded = await load(
        cloud,
        new URL(openCloud + asset[1]),
        'GET',
        { ...headers, 'x-api-key': key() },
        Buffer.alloc(0),
      );
      if (upgraded.status === 200 && located(upgraded.body)) {
        answer = upgraded;
        stats.upgraded++;
      } else if (upgraded.status === 200 && refused(upgraded)) answer = upgraded;
      else if (upgraded.status >= 500 || upgraded.status === 200)
        return fail(502, 'Open Cloud returned no asset location or refusal');
      else turnedDown(upgraded);
    }
    stats.forwarded++;
    // Kept: a file, an asset's location, and Roblox's refusal of an asset (not a failure on the way to it).
    const refusal = asset && !located(answer.body) && refused(answer);
    const complete = thumbnail
      ? cdnFile(thumbnailLocation(answer.body))
      : !asset || cdnFile(located(answer.body));
    const shared = !personal.has(file);
    if (
      shared &&
      cacheable &&
      (texture ? refusedBatch(answer) : refusal || (answer.status === 200 && complete))
    ) {
      mkdirSync(kept, { recursive: true });
      writeFileSync(file, answer.body);
      writeFileSync(
        file + '.json',
        JSON.stringify({
          status: answer.status,
          headers: answer.headers,
          at: Date.now(),
          keyed: keyed(),
        }),
      );
    }
    send(answer, shared);
  } catch (e) {
    if (late || (fallback && e instanceof AssetUnavailable)) {
      stats.stale++;
      return send(saved);
    }
    if (e instanceof AssetUnavailable) return fail(e.status, e.message, e.retryAfter);
    fail(502, String(e.cause?.message || e.message || e));
  }
}

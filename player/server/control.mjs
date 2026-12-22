import { isAbsolute } from 'node:path';
import { pathToFileURL } from 'node:url';

const version = 'banana-control-v1';

const largest = 32 * 1024 * 1024;

const accountMethods = ['arrives', 'arrive', 'handles', 'handle', 'user', 'portrait', 'assetToken'];

const sameOrigin = (req, origin, required) =>
  req.headers.host === new URL(origin).host &&
  req.headers['sec-fetch-site'] === 'same-origin' &&
  ((!required && req.headers.origin === undefined) || req.headers.origin === origin);

async function adapter(entry, photograph) {
  if (!entry) return;
  try {
    const url = isAbsolute(entry) ? pathToFileURL(entry) : new URL(entry);
    if (
      url.protocol !== 'file:' ||
      url.hostname ||
      url.search ||
      url.hash ||
      (!isAbsolute(entry) && !entry.startsWith('file:/'))
    )
      throw Error('Expected a local file');
    const module = await import(url.href);
    if (
      module.version !== version ||
      typeof module.handle !== 'function' ||
      (module.shutdown !== undefined && typeof module.shutdown !== 'function') ||
      (module.openAccount !== undefined && typeof module.openAccount !== 'function') ||
      (module.openPhotos !== undefined && typeof module.openPhotos !== 'function') ||
      (module.testWorld !== undefined && typeof module.testWorld !== 'function')
    )
      throw Error('Incompatible control adapter');
    const account = module.openAccount?.();
    if (account && accountMethods.some((name) => typeof account[name] !== 'function'))
      throw Error('Incompatible account');
    module.openPhotos?.(photograph);
    const photos = !!module.openPhotos;
    const { handle, shutdown, testWorld } = module;
    return { handle, shutdown, account, photos, testWorld };
  } catch {
    // Never print the adapter's initialization error, which can include credentials.
    console.warn(
      'CITY_CONTROL unavailable. Expected a local ' + version + ' adapter. AI disabled.',
    );
  }
}

export async function loadControl(entry, photograph) {
  let control = await adapter(entry, photograph);
  return {
    connected: !!control,
    account: control?.account,
    photos: !!control?.photos,
    async handle(req, res, path, origin) {
      if (!control) return res.writeHead(503).end();
      const turn = path === 'api/turn';
      if (!sameOrigin(req, origin, turn)) return res.writeHead(403).end();
      if (req.method !== (turn ? 'POST' : 'GET')) return res.writeHead(405).end();
      await control.handle(req, res, path, origin);
    },
    async testWorld(req, job, origin) {
      if (!control?.testWorld || !sameOrigin(req, origin, true)) return;
      try {
        const model = (await control.testWorld(req, job, origin))?.model;
        if (typeof model !== 'string' || !model.startsWith('<roblox')) return;
        if (Buffer.byteLength(model) <= largest) return model;
      } catch {
        // The reason can quote the creator's work.
        console.warn('CITY_CONTROL could not build a test world.');
      }
    },
    close() {
      const open = control;
      control = undefined;
      open?.shutdown?.();
    },
  };
}

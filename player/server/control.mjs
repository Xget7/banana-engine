import { isAbsolute } from 'node:path';
import { pathToFileURL } from 'node:url';

const version = 'banana-control-v1';

const accountMethods = ['arrives', 'arrive', 'handles', 'handle', 'user', 'portrait', 'assetToken'];

async function adapter(entry) {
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
      (module.openAccount !== undefined && typeof module.openAccount !== 'function')
    )
      throw Error('Incompatible control adapter');
    const account = module.openAccount?.();
    if (account && accountMethods.some((name) => typeof account[name] !== 'function'))
      throw Error('Incompatible account');
    return { handle: module.handle, shutdown: module.shutdown, account };
  } catch {
    // Never print the adapter's initialization error, which can include credentials.
    console.warn(
      'CITY_CONTROL unavailable. Expected a local ' + version + ' adapter. AI disabled.',
    );
  }
}

export async function loadControl(entry) {
  let control = await adapter(entry);
  return {
    connected: !!control,
    account: control?.account,
    async handle(req, res, path, origin) {
      if (!control) return res.writeHead(503).end();
      const turn = path === 'api/turn';
      if (
        req.headers.host !== new URL(origin).host ||
        req.headers['sec-fetch-site'] !== 'same-origin' ||
        ((turn || req.headers.origin !== undefined) && req.headers.origin !== origin)
      )
        return res.writeHead(403).end();
      if (req.method !== (turn ? 'POST' : 'GET')) return res.writeHead(405).end();
      await control.handle(req, res, path, origin);
    },
    close() {
      const open = control;
      control = undefined;
      open?.shutdown?.();
    },
  };
}

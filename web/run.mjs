import { spawn } from 'node:child_process';
import {
  appendFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:http';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromeFlags, chromePath } from './chrome.mjs';
import { loadAddon } from './server/addon.mjs';
import { packageFile, packageIndex } from './server/packages.mjs';
import { relay, relayStats } from './server/relay.mjs';
import { responses } from './server/responses.mjs';
import { sync } from './server/sync.mjs';

const launched = process.cwd();
process.chdir(fileURLToPath(new URL('.', import.meta.url)));
const manual = process.argv.includes('--serve');

// The tab's own files, which the page asks for by name.
import { runtimeFiles } from './server/runtime-files.mjs';

const own = runtimeFiles(process.argv[2] || '', process.env);
// An add-on (addon.mjs): ADDON names its folder, from where this server was started. It takes none of the tab's names.
const addon = process.env.ADDON
  ? await loadAddon(
      process.env.ADDON,
      launched,
      new Set([
        ...own.keys(),
        'addon',
        'result',
        'input',
        'perf',
        'relay',
        'relay-stats',
        'sync',
        'shot',
        'favicon.ico',
        'packages',
        'packs',
      ]),
      { manual, world: process.env.WORLD },
    )
  : null;
// What each kind of file is served as, by its name's ending.
const types = new Map(
  Object.entries({
    js: 'text/javascript',
    mjs: 'text/javascript',
    wasm: 'application/wasm',
    html: 'text/html',
    css: 'text/css',
    json: 'application/json',
    svg: 'image/svg+xml',
    png: 'image/png',
    txt: 'text/plain',
  }),
);
// The place the tab loads: WORLD names another file than the usual one, or the add-on does.
const fixture =
  process.env.WORLD ||
  addon?.world ||
  fileURLToPath(new URL('../fixtures/xget.rbxl', import.meta.url));
// Bind the optional cache to this exact local place. A live file swap
// without restarting the lab automatically uses the ordinary relay.
let packs;
if (process.env.WORLD_PACKS) {
  try {
    const { openPacks } = await import('./server/world-packs.mjs');
    packs = await openPacks(process.env.WORLD_PACKS, readFileSync(fixture));
  } catch {
    console.error('[packs] Cache unavailable. Using direct relay.');
  }
}
const server = createServer(async (req, res) => {
  const url = new URL(req.url, origin);
  if (addon?.arrive(req, res, { url, origin })) return;
  // An add-on's page is asked for by its address and is a file of the add-on's.
  const page = addon?.page(url.pathname.slice(1));
  const inside = addon?.view(url.pathname.slice(1));
  const served = inside?.addon ?? addon;
  const path = page || (inside ? inside.path : url.pathname.slice(1)) || 'index.html';
  // Who may ask: this server under its own name (not another site's name pointed at this machine), and its own
  // pages. Another site can send its visitor to a page, as a link does; it gets nothing else, its own requests
  // refused whether the browser names their origin or only says they come from elsewhere.
  const elsewhere = req.headers['sec-fetch-site'] === 'cross-site',
    visit =
      !inside && req.headers['sec-fetch-mode'] === 'navigate' && (path === 'index.html' || page);
  if (
    visit &&
    req.headers['sec-fetch-dest'] === 'document' &&
    !req.headers.origin &&
    ['GET', 'HEAD'].includes(req.method) &&
    req.headers.host === 'localhost:' + server.address().port
  ) {
    res
      .writeHead(307, { Location: origin + url.pathname + url.search, 'Cache-Control': 'no-store' })
      .end();
    return;
  }
  if (
    req.headers.host !== origin.slice(7) ||
    (req.headers.origin && req.headers.origin !== origin) ||
    (elsewhere && !visit)
  ) {
    res.writeHead(403).end();
    return;
  }
  const whole = (done) => {
    const parts = [];
    req.on('data', (b) => parts.push(b));
    req.on('end', () => done(Buffer.concat(parts)));
  };
  if (path.startsWith('packs/')) {
    if (!packs) res.writeHead(404).end();
    else packs.route(req, res, path).catch(() => res.destroy());
    return;
  }
  // What the add-on answers itself, then what the page and the worker are told of it.
  const reply = responses(res);
  const asked = { path, url, whole, origin, json: reply.json, id: inside?.id };
  if (await served?.route(req, res, asked)) return;
  if (path === 'addon') {
    reply.json(200, served?.manifest || {});
    return;
  }
  if (path === 'result' && req.method === 'POST') {
    let data = '';
    req.on('data', (b) => (data += b));
    req.on('end', () => {
      console.log(data);
      res.end('ok');
      if (!manual) close(data.includes('"failure"') ? 1 : 0);
    });
    return;
  }
  // A test's page asks here for input the browser itself delivers, as a player's would be (`input` below).
  if (path === 'input' && req.method === 'POST' && !manual) {
    whole((body) =>
      Promise.resolve()
        .then(() => input(JSON.parse(body)))
        .then(
          () => res.end('ok'),
          (e) => res.writeHead(500).end(String(e)),
        ),
    );
    return;
  }
  // What a played page measured (perf.js), a line each time it tells: kept for a session someone plays by hand.
  if (path === 'perf' && req.method === 'POST') {
    whole((body) => {
      if (manual && body.length < 20000) {
        try {
          const line = JSON.stringify(JSON.parse(body));
          mkdirSync('../out', { recursive: true });
          appendFileSync(process.env.PERF || '../out/perf.jsonl', line + '\n');
        } catch {}
      }
      res.end('ok');
    });
    return;
  }
  // A test's model file (MODEL), answered as Roblox answers for an asset: where the id's file is, then the file.
  if (
    path === 'relay' &&
    process.env.MODEL &&
    !manual &&
    /\/(assetId|local-model)\/8000000000000001$/.test(req.headers['x-relay-url'] || '')
  ) {
    res.writeHead(200, { 'x-relay': '1', 'content-type': 'application/octet-stream' });
    res.end(
      req.headers['x-relay-url'].includes('assetId')
        ? JSON.stringify({
            locations: [
              {
                assetFormat: 'source',
                location: 'https://rbxcdn.com/local-model/8000000000000001',
              },
            ],
          })
        : readFileSync(process.env.MODEL),
    );
    return;
  }
  if (path === 'relay' && req.method === 'POST') {
    whole((body) => relay(req, res, body, packs?.capture, () => served?.assetToken(req, origin)));
    return;
  }
  // The place's sync with Roblox: what this server can do, a place pulled by its id, a place file saved back (sync.mjs).
  if (path === 'sync' || path.startsWith('sync/')) {
    whole((body) => sync(req, reply, url, body));
    return;
  }
  // The page has no icon; a browser asks for one all the same.
  if (path === 'favicon.ico') {
    res.writeHead(204).end();
    return;
  }
  if (path === 'relay-stats') {
    reply.json(200, { ...relayStats(), packs: packs?.stats });
    return;
  }
  if (path === 'packages/index') {
    reply.json(200, packageIndex());
    return;
  }
  if (path.startsWith('packages/')) {
    const bytes = packageFile(decodeURIComponent(path.slice(9)));
    if (!bytes) {
      res.writeHead(404).end();
      return;
    }
    res.setHeader('Content-Type', 'application/octet-stream');
    res.end(bytes);
    return;
  }
  // What the canvas showed, as a PNG, for a run asked to keep it (?shot): SHOT names the file.
  if (path === 'shot' && req.method === 'POST') {
    whole((png) => {
      const file = process.env.SHOT || 'shot.png';
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, png);
      res.end('ok');
    });
    return;
  }
  const added = !own.has(path) && served?.file(path);
  if (!own.has(path) && !added) {
    res.writeHead(404).end();
    return;
  }
  if (process.argv[2]?.includes('bridge')) {
    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
    res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
  }
  res.setHeader('Cache-Control', 'no-store');
  res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');
  // The tab may frame an add-on's page; nothing else may frame any of them.
  res.setHeader(
    'Content-Security-Policy',
    "default-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; connect-src 'self'; img-src 'self' data:; frame-ancestors " +
      (page || inside ? "'self'" : "'none'"),
  );
  res.setHeader('Content-Type', types.get(path.split('.').pop()) || 'application/octet-stream');
  if (added) {
    res.end(added);
    return;
  }
  if (path === 'browser.wasm') res.setHeader('Content-Encoding', 'gzip');
  const file = path === 'world' ? fixture : own.get(path);
  try {
    const bytes = readFileSync(file);
    if (path === 'world' && packs?.matches(bytes)) res.setHeader('x-world-pack', packs.world);
    res.end(bytes);
  } catch {
    res.writeHead(404).end();
  }
});
// PORT fixes the address, so a page left open keeps working across restarts.
server.listen(+process.env.PORT || 0, '127.0.0.1');
await new Promise((r) => server.once('listening', r));
const origin = 'http://127.0.0.1:' + server.address().port;
console.log(origin);
let chrome, timer, profile;
// The browser has no use for these secrets: it is started without them.
const {
  ROBLOX_OPEN_CLOUD_API_KEY: _,
  ROBLOX_OAUTH_CLIENT_SECRET: __,
  BANANA_SESSION_KEY: ___,
  ...keyless
} = process.env;
// One input event (a method of the DevTools protocol's Input domain and its parameters), sent to the page
// through the browser's debugging port: the browser treats it as the player's own, which an event made by
// the page's script is not. Its own rules then hold as they do for a player: no sound and no held mouse
// before a key or a press.
let debug;
async function input({ method, params }) {
  // Input, and the window's size: nothing else of the browser is the page's to ask for.
  if (!/^Input\.\w+$/.test(method) && method !== 'Emulation.setDeviceMetricsOverride')
    throw Error('not an input: ' + method);
  debug ??= (async () => {
    const file = process.cwd() + '/' + profile + '/DevToolsActivePort';
    let port;
    for (let i = 0; i < 100 && !port; i++) {
      try {
        port = readFileSync(file, 'utf8').split('\n')[0];
      } catch {
        await new Promise((r) => setTimeout(r, 50));
      }
    }
    const pages = await (await fetch('http://127.0.0.1:' + port + '/json/list')).json();
    const socket = new WebSocket(
      pages.find((page) => page.url.startsWith(origin)).webSocketDebuggerUrl,
    );
    await new Promise((opened, failed) => {
      socket.onopen = opened;
      socket.onerror = failed;
    });
    const waiting = new Map();
    let last = 0;
    socket.onmessage = ({ data }) => {
      const answer = JSON.parse(data);
      waiting.get(answer.id)?.(answer);
      waiting.delete(answer.id);
    };
    return (method, params) =>
      new Promise((done, failed) => {
        const id = ++last;
        waiting.set(id, (answer) =>
          answer.error ? failed(Error(answer.error.message)) : done(answer.result),
        );
        socket.send(JSON.stringify({ id, method, params }));
      });
  })();
  return (await debug)(method, params);
}
function close(code) {
  addon?.close();
  clearTimeout(timer);
  process.exitCode = code;
  server.close();
  server.closeAllConnections();
  chrome?.kill();
}
process.on('SIGINT', () => close(130));
process.on('SIGTERM', () => close(143));
if (!manual) {
  const browser = chromePath();
  profile = mkdtempSync('./chrome-');
  // SCALE: the display's pixels to each CSS pixel, as on a dense display; the browser's own otherwise. Emulating one
  // through the debugging port changes devicePixelRatio but not the pixels the page is drawn into.
  const scale = process.env.SCALE ? ['--force-device-scale-factor=' + process.env.SCALE] : [];
  chrome = spawn(
    browser,
    [
      '--headless',
      ...chromeFlags,
      '--window-size=1280,900',
      ...scale,
      '--remote-debugging-port=0',
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-background-networking',
      '--disable-sync',
      '--user-data-dir=' + process.cwd() + '/' + profile,
      origin + '/?' + (process.argv[2] || ''),
    ],
    { stdio: ['ignore', 'ignore', 'inherit'], env: keyless },
  );
  timer = setTimeout(() => close(2), +process.env.TIMEOUT || 60000);
  chrome.once('exit', () => {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
    if (server.listening) close(3);
  });
}

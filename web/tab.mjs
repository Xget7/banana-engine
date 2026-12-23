// A page of the lab server (`run.mjs play --serve`) in headless Chrome, watched from outside through the browser's
// debugging port: what the tests that play the page as a person does (manual.mjs, sync.tab.mjs) share.
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';
import { chromeFlags, chromePath } from './chrome.mjs';
import { record } from './tests/record.mjs';

process.chdir(fileURLToPath(new URL('.', import.meta.url)));
export const wait = (ms) => new Promise((done) => setTimeout(done, ms));

/** A PNG's pixels, four bytes each: 8 bits a channel, with or without alpha, not interlaced (what a browser's screenshot is). */
export function rgba(png) {
  let width, height, channels;
  const packed = [];
  for (let at = 8; at < png.length; ) {
    const length = png.readUInt32BE(at),
      type = png.toString('latin1', at + 4, at + 8),
      data = png.subarray(at + 8, at + 8 + length);
    if (type === 'IHDR') {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      channels = { 2: 3, 6: 4 }[data[9]];
      if (data[8] !== 8 || !channels || data[12]) throw Error('a PNG of a kind this does not read');
    }
    if (type === 'IDAT') packed.push(data);
    at += 12 + length;
  }
  const lines = inflateSync(Buffer.concat(packed)),
    row = width * channels,
    out = new Uint8Array(width * height * 4).fill(255);
  const paeth = (a, b, c) => {
    const p = a + b - c,
      pa = Math.abs(p - a),
      pb = Math.abs(p - b),
      pc = Math.abs(p - c);
    return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
  };
  // Each line says how it was filtered: from the pixel to the left (a), the line above (b), or both and their corner (c).
  for (let y = 0, before = new Uint8Array(row); y < height; y++) {
    const filter = lines[y * (row + 1)],
      line = lines.subarray(y * (row + 1) + 1, (y + 1) * (row + 1));
    for (let x = 0; x < row; x++) {
      const a = x < channels ? 0 : line[x - channels],
        b = before[x],
        c = x < channels ? 0 : before[x - channels];
      line[x] = (line[x] + [0, a, b, (a + b) >> 1, paeth(a, b, c)][filter]) & 255;
    }
    for (let x = 0; x < width; x++)
      for (let c = 0; c < channels; c++) out[(y * width + x) * 4 + c] = line[x * channels + c];
    before = line;
  }
  return out;
}

/**
 * Starts the server (with `env` added to its environment and `node` to its own arguments), opens `query` and
 * resolves once the page is on its way. The tab is watched from before the page's first script: `complaints` fills
 * with what the page or the browser complains of from then on, and each of `early`, a script, runs in the page
 * before the page's own. `heard` fills with the lines the server writes to its error output.
 */
export async function openTab({
  query = 'play',
  env = {},
  node = [],
  early = [],
  focused = false,
  deviceScaleFactor,
  pagePath = '',
  flags = [],
  profiles = '.',
} = {}) {
  const browser = chromePath();
  const server = spawn(process.execPath, [...node, 'run.mjs', 'play', '--serve'], {
    env: { ...process.env, ...env, PORT: '0' },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  const heard = [];
  server.stderr.on('data', (text) => {
    process.stderr.write(text);
    heard.push(...String(text).split('\n').filter(Boolean));
  });
  const origin = await new Promise((done) =>
    server.stdout.once('data', (line) => done(String(line).trim().split('\n')[0])),
  );
  const profile = mkdtempSync(resolve(profiles, 'chrome-'));
  // The browser has no use for a key: it is started without one, the server's own or a test's.
  const {
    ROBLOX_OPEN_CLOUD_API_KEY: _,
    ROBLOX_OAUTH_CLIENT_SECRET: __,
    BANANA_SESSION_KEY: ___,
    ...keyless
  } = process.env;
  const chrome = spawn(
    browser,
    [
      '--headless',
      ...chromeFlags,
      ...(deviceScaleFactor ? ['--force-device-scale-factor=' + deviceScaleFactor] : []),
      '--window-size=1280,900',
      '--remote-debugging-port=0',
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-background-networking',
      '--disable-sync',
      '--user-data-dir=' + profile,
      ...flags,
      'about:blank',
    ],
    { stdio: 'ignore', env: keyless },
  );
  // A process told to stop, once it is gone; one that takes more than five seconds is killed outright.
  const stop = (child) =>
    new Promise((gone) => {
      if (child.exitCode !== null || child.signalCode !== null) return gone();
      const late = setTimeout(() => child.kill('SIGKILL'), 5000);
      child.once('exit', () => {
        clearTimeout(late);
        gone();
      });
      child.kill();
    });
  // The browser writes its profile until it has stopped.
  let video;
  const close = async () => {
    try {
      await video?.finish();
    } finally {
      await Promise.all([stop(chrome), stop(server)]);
      rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
    }
  };
  try {
    let port;
    for (let i = 0; i < 200 && !port; i++) {
      try {
        port = readFileSync(profile + '/DevToolsActivePort', 'utf8').split('\n')[0];
      } catch {
        await wait(50);
      }
    }
    let page;
    for (let i = 0; i < 100 && !page; i++) {
      page = (await (await fetch('http://127.0.0.1:' + port + '/json/list')).json()).find(
        (page) => page.type === 'page',
      );
      if (!page) await wait(50);
    }
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((opened, refused) => {
      socket.onopen = opened;
      socket.onerror = refused;
    });
    const waiting = new Map(),
      complaints = [];
    socket.onclose = () => {
      for (const respond of waiting.values()) respond({ error: { message: 'tab closed' } });
      waiting.clear();
    };
    let last = 0;
    socket.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      if (message.id) {
        waiting.get(message.id)?.(message);
        waiting.delete(message.id);
        return;
      }
      if (message.method === 'Page.screencastFrame') {
        video.update(message.params.data);
        send('Page.screencastFrameAck', { sessionId: message.params.sessionId }).catch(() => {});
      }
      if (message.method === 'Runtime.exceptionThrown')
        complaints.push(
          message.params.exceptionDetails.exception?.description ||
            message.params.exceptionDetails.text,
        );
      if (
        message.method === 'Runtime.consoleAPICalled' &&
        ['error', 'warning'].includes(message.params.type)
      )
        complaints.push(message.params.args.map((a) => a.value ?? a.description).join(' '));
      if (
        message.method === 'Log.entryAdded' &&
        ['error', 'warning'].includes(message.params.entry.level)
      )
        complaints.push(message.params.entry.text + ' ' + (message.params.entry.url || ''));
    };
    /** One of the debugging protocol's methods. */
    const send = (method, params = {}) =>
      new Promise((done, refused) => {
        const id = ++last;
        waiting.set(id, (answer) =>
          answer.error ? refused(Error(method + ': ' + answer.error.message)) : done(answer.result),
        );
        socket.send(JSON.stringify({ id, method, params }));
      });
    /** What an expression is worth in the page. */
    const read = async (expression) =>
      (await send('Runtime.evaluate', { expression, returnByValue: true })).result.value;
    /** Keeps what the window shows in ../out/tab/<name>.png. */
    const keep = async (name) =>
      writeFileSync(
        '../out/tab/' + name + '.png',
        Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'),
      );
    /**
     * What the window shows, small: how many colors, and a hash to tell two pictures apart.
     * It is the browser's own picture of the window, as a person sees it. The canvas read from a script of the
     * page's is blank about every other time: a WebGPU canvas keeps its picture only until the browser has shown it.
     */
    const picture = async () => {
      const { width, height } = await read('({width:innerWidth,height:innerHeight})');
      const { data } = await send('Page.captureScreenshot', {
        format: 'png',
        clip: { x: 0, y: 0, width, height, scale: 96 / width },
      });
      const pixels = new Uint32Array(rgba(Buffer.from(data, 'base64')).buffer);
      return [
        new Set(pixels).size,
        pixels.reduce((h, v) => Math.imul(h ^ v, 16777619), 2166136261) >>> 0,
      ];
    };
    // The browser runs a script on each new document only while it reports on the page.
    await send('Runtime.enable');
    await send('Log.enable');
    await send('Page.enable');
    if (focused) await send('Emulation.setFocusEmulationEnabled', { enabled: true });
    for (const source of early) await send('Page.addScriptToEvaluateOnNewDocument', { source });
    // A person types the address: the browser's own navigation, from no site.
    const began = Date.now();
    await send('Page.navigate', { url: origin + '/' + encodeURIComponent(pagePath) + '?' + query });
    if (process.env.VIDEO) {
      video = record(process.env.VIDEO);
      await send('Page.startScreencast', { format: 'jpeg', quality: 86 });
    }
    /** Elapsed time in ms until the first frame is presented. */
    const firstFrame = async () => {
      let presented = false;
      while (!presented && Date.now() - began < 60000) {
        await wait(100);
        presented = await read('window.rookLoad?.firstFrameMs != null');
      }
      if (!presented)
        throw Error(
          'the first frame never came: ' +
            (await read('document.getElementById("out").textContent')).slice(0, 400),
        );
      return Date.now() - began;
    };
    /** Waits until an expression is true in the page, or fails saying what it waited for. */
    const until = async (expression, what, ms = 30000) => {
      for (const start = Date.now(); Date.now() - start < ms; await wait(100))
        if (await read(expression)) return;
      throw Error('never happened: ' + what);
    };
    /** Real input must wait until the overlay no longer covers the scene. */
    const playable = async () => {
      await until(
        'window.rookLoad?.readyMs!=null || window.rookLoad?.state==="error"',
        'initial content settled',
        360000,
      );
      const { error, readyMs } = await read('window.rookLoad');
      if (error) throw Error(error);
      return readyMs;
    };
    return {
      origin,
      chromePid: chrome.pid,
      send,
      read,
      keep,
      picture,
      firstFrame,
      playable,
      until,
      complaints,
      heard,
      close,
    };
  } catch (e) {
    await close();
    throw e;
  }
}

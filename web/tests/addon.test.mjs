// The add-on seam's rules (addon.mjs, run.mjs): `node --test tests/addon.test.mjs`. The add-on is addon-check, the one the
// tab's check plays; others are made here in the scratch folder SCRATCH names (the system's otherwise).

import { strict as assert } from 'node:assert';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { request } from 'node:http';
import { tmpdir } from 'node:os';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { loadAddon } from '../server/addon.mjs';

const here = fileURLToPath(new URL('../', import.meta.url));

/** An add-on folder whose addon.mjs gives `made` (a JavaScript expression), with `files` beside it. */
function folder(made, files = {}) {
  const at = mkdtempSync((process.env.SCRATCH || tmpdir()) + '/addon-');
  writeFileSync(at + '/addon.mjs', 'export default context=>(' + made + ')');
  for (const [name, text] of Object.entries(files)) writeFileSync(at + '/' + name, text);
  return at;
}
const reserved = new Set(['index.html', 'play.js', 'relay', 'packages']);

test('an add-on names only plain files of its own folder, none the tab uses', async () => {
  for (const [made, complaint] of [
    ['{page:["../web/play.js"]}', /not a plain file name/],
    ['{files:["/etc/hosts"]}', /not a plain file name/],
    ['{page:["play.js"]}', /takes a name the tab uses/],
    ['{files:["packages/x.rbxm"]}', /takes a name the tab uses/],
    ['{pages:{relay:"x.html"}}', /page address/],
    ['{events:["Fire(1)"]}', /not a plain name/],
    ['{route:1}', /route is not a function/],
    ['{server:"a.luau"}', /server is not a list/],
  ]) {
    const at = folder(made);
    await assert.rejects(loadAddon(at, here, reserved, {}), complaint, made);
    rmSync(at, { recursive: true });
  }
});

test('an add-on serves what it names and nothing else of its folder', async () => {
  const at = folder('{page:["a.js"],world:"w.rbxl",pages:{tickets:"t.html"}}', {
    'a.js': 'a',
    'b.js': 'b',
    't.html': 't',
  });
  const addon = await loadAddon(at, here, reserved, {});
  assert.equal(String(addon.file('a.js')), 'a');
  assert.equal(addon.file('b.js'), undefined, 'a file it does not name');
  assert.equal(String(addon.file('t.html')), 't');
  assert.equal(addon.page('tickets'), 't.html');
  assert.equal(addon.world, at + '/w.rbxl');
  assert.deepEqual(addon.manifest, {
    title: undefined,
    styles: [],
    page: ['a.js'],
    server: [],
    client: [],
    events: [],
  });
  rmSync(at, { recursive: true });
});

test('the add-on is called with whether a person plays and the place WORLD names', async () => {
  const at = folder('{title:JSON.stringify(context)}');
  assert.equal(
    (await loadAddon(at, here, reserved, { manual: true, world: 'x.rbxl' })).manifest.title,
    '{"manual":true,"world":"x.rbxl"}',
  );
  rmSync(at, { recursive: true });
});

/** run.mjs serving by hand with `env` added; resolves to its origin and a way to stop it. */
async function serve(env) {
  const server = spawn(process.execPath, ['run.mjs', 'play', '--serve'], {
    cwd: here,
    env: { ...process.env, PORT: '0', ...env },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let failed = '';
  server.stderr.on('data', (text) => (failed += text));
  const origin = await new Promise((done, refused) => {
    server.stdout.once('data', (line) => done(String(line).trim().split('\n')[0]));
    server.once('exit', (code) => refused(Error('the server stopped (' + code + '): ' + failed)));
  });
  return {
    origin,
    stop: () =>
      new Promise((done) => {
        server.once('exit', done);
        server.kill();
      }),
  };
}

test('the server serves the add-on beside the tab', { timeout: 20000 }, async () => {
  const { origin, stop } = await serve({ ADDON: 'addon-check' });
  try {
    // Headers as a browser sends them, which fetch here would add to: status, headers and text.
    const get = (path, headers = {}) =>
      new Promise((done, failed) =>
        request(origin + '/' + path, { headers }, (answer) => {
          const parts = [];
          answer.on('data', (part) => parts.push(part));
          answer.on('end', () => {
            const text = String(Buffer.concat(parts));
            done({
              status: answer.statusCode,
              headers: { get: (name) => answer.headers[name] },
              text: async () => text,
              json: async () => JSON.parse(text),
            });
          });
        })
          .on('error', failed)
          .end(),
      );
    assert.deepEqual(await (await get('addon')).json(), {
      title: 'Add-on check',
      styles: ['check.css'],
      page: ['page.js'],
      server: ['server.luau'],
      client: ['client.luau'],
      events: ['AddonCheck'],
    });
    const style = await get('check.css');
    assert.equal(style.headers.get('content-type'), 'text/css');
    assert.match(await style.text(), /--addon-check/);
    assert.equal(await (await get('note.txt')).text(), 'An add-on file the page may fetch.\n');
    assert.equal((await get('addon.mjs')).status, 404, "the add-on's own code is not served");
    assert.equal((await get('..%2Fplay.js')).status, 404);
    assert.equal(await (await get('addon-check/ping')).text(), 'pong by hand', 'its own route');
    // A person may open the add-on's page from elsewhere, as they may the tab, and the tab may frame it.
    const page = await get('note', {
      'sec-fetch-site': 'cross-site',
      'sec-fetch-mode': 'navigate',
    });
    assert.equal(page.status, 200);
    assert.match(page.headers.get('content-security-policy'), /frame-ancestors 'self'/);
    assert.match(await page.text(), /An add-on page/);
    assert.equal(
      (await get('note.txt', { 'sec-fetch-site': 'cross-site' })).status,
      403,
      'another site gets nothing else',
    );
    assert.match(
      (await get('index.html')).headers.get('content-security-policy'),
      /frame-ancestors 'none'/,
    );
  } finally {
    await stop();
  }
});

test('localhost sends a person to the one address and answers nothing else', {
  timeout: 20000,
}, async () => {
  const { origin, stop } = await serve({ ADDON: 'addon-check' });
  try {
    const { host, port } = new URL(origin);
    const visit = { 'sec-fetch-mode': 'navigate', 'sec-fetch-dest': 'document' };
    const ask = (path, headers = {}, method = 'GET') =>
      new Promise((done, failed) =>
        request(
          origin,
          { path, method, headers: { host: 'localhost:' + port, ...headers } },
          (answer) => {
            answer.resume();
            done({ status: answer.statusCode, location: answer.headers.location });
          },
        )
          .on('error', failed)
          .end(),
      );
    for (const path of ['/', '/?play', '/?play&user=156', '/note?a=%2F'])
      assert.deepEqual(await ask(path, visit), { status: 307, location: origin + path }, path);
    assert.deepEqual(await ask('/?play', visit, 'HEAD'), {
      status: 307,
      location: origin + '/?play',
    });
    const refused = { status: 403, location: undefined };
    for (const [path, headers, method] of [
      ['/?play', {}],
      ['/?play', { ...visit, 'sec-fetch-dest': 'iframe' }],
      ['/?play', { ...visit, origin: 'http://localhost:' + port }],
      ['/?play', visit, 'POST'],
      ['/?play', { ...visit, host: 'localhost:1' }],
      ['/?play', { ...visit, host: 'example.invalid:' + port }],
      ['/?play', { ...visit, host: 'localhost.example.invalid:' + port }],
      ['/api/hud', visit],
      ['/api/turn', visit, 'POST'],
      ['/relay', visit, 'POST'],
      ['/world', visit],
      ['/play.js', visit],
      ['//example.invalid/world', visit],
    ])
      assert.deepEqual(await ask(path, headers, method), refused, method + ' ' + path);
    assert.deepEqual(await ask('//example.invalid/', visit), {
      status: 307,
      location: origin + '/',
    });
    assert.equal((await ask('/?play', { ...visit, host })).status, 200);
  } finally {
    await stop();
  }
});

test('without an add-on the server says so and serves none', { timeout: 20000 }, async () => {
  const { origin, stop } = await serve({ ADDON: '' });
  try {
    assert.deepEqual(await (await fetch(origin + '/addon')).json(), {});
    assert.equal(
      await (await fetch(origin + '/pose.luau')).text(),
      readFileSync(here + 'scenarios/pose.luau', 'utf8'),
    );
    for (const name of [
      'note.txt',
      'scenarios/pose.luau',
      'server/addon.mjs',
      'tests/addon.test.mjs',
    ])
      assert.equal((await fetch(origin + '/' + name)).status, 404, name);
  } finally {
    await stop();
  }
});

test('a server whose add-on is wrong does not start', { timeout: 20000 }, async () => {
  const at = folder('{page:["play.js"]}');
  // One that starts all the same is stopped, and fails the test.
  const outcome = await serve({ ADDON: at }).then(
    ({ stop }) => stop().then(() => 'it started'),
    (e) => String(e),
  );
  assert.match(outcome, /takes a name the tab uses/);
  rmSync(at, { recursive: true });
});

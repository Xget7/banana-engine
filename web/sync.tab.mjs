// A place's round trip with Roblox, in the page a person opens: `node sync.tab.mjs`.
// The server has a key and a place to save to; Open Cloud is played by the stand-in inside the server's process
// (roblox-standin.preload.mjs), so what is tested is the server and the page as they ship, up to Roblox's door.
// The page is opened with `place=777`: it pulls that place from Roblox, plays it, offers to save it, and after a
// yes the same file is back on Roblox as a new version. A page from elsewhere can make the server do neither.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { request } from 'node:http';
import { openTab } from './tab.mjs';

const tab = await openTab({
  query: 'play&place=777',
  node: ['--import', './tests/roblox-standin.preload.mjs'],
  env: {
    ROBLOX_OPEN_CLOUD_API_KEY: 'test-key',
    ROBLOX_PLACE_ID: '777',
    ROBLOX_UNIVERSE_ID: '55',
    STANDIN_LOST_AFTER: '1',
  },
});
const { origin, read, keep, picture, complaints, heard } = tab;
// What the stand-in was asked, in order.
const asked = () =>
  heard.filter((line) => line.startsWith('[stand-in] ')).map((line) => JSON.parse(line.slice(11)));
const bar = () => read('document.getElementById("sync").textContent');
// One request made by hand, with the headers a browser would set itself: its status.
const plain = (path, headers, method = 'GET') =>
  new Promise((done, failed) => {
    const { hostname, port } = new URL(origin);
    request({ hostname, port, path, method, headers }, (answer) => {
      answer.resume();
      done(answer.statusCode);
    })
      .once('error', failed)
      .end();
  });
const press = (text) =>
  read(
    `[...document.querySelectorAll('#sync button')].find(b=>b.textContent===${JSON.stringify(text)}).click()`,
  );
let failed;
try {
  const first = await tab.firstFrame();
  await tab.playable();
  const drawn = await picture();
  await keep('sync-1');
  assert(drawn[0] > 100, 'the pulled place is drawn: ' + drawn[0] + ' colors');
  const pulls = asked();
  assert.deepEqual(
    pulls.slice(0, 2).map(({ method, host, path, keyed }) => [method, host, path, keyed]),
    [
      ['GET', 'apis.roblox.com', '/asset-delivery-api/v1/assetId/777', true],
      ['GET', 'sc0.rbxcdn.com', pulls[1].path, false],
    ],
    'the place came from Roblox by its id, and the key stayed with Open Cloud',
  );

  // The page offers the save, names the place, and sends nothing until told to.
  await tab.until('!document.getElementById("sync").hidden', 'the save is offered');
  assert.equal(await bar(), 'Save to Roblox');
  await press('Save to Roblox');
  // The question says what would be sent and where to.
  assert.equal(
    await bar(),
    'Send the file this tab loaded from place 777 back to Roblox place 777 as a new version?SaveSave and publishCancel',
  );
  await press('Cancel');
  assert.equal(await bar(), 'Save to Roblox');
  assert(!asked().some((request) => request.method === 'PATCH'), 'a save was sent before a yes');
  await press('Save to Roblox');
  await press('Save');
  await tab.until(
    'document.getElementById("sync").textContent.includes("version")',
    'the page says how the save went',
  );
  assert.equal(await bar(), 'Place 777 is at version 2 on Roblox, saved and not published.OK');
  await keep('sync-2');
  const upload = asked().find((request) => request.method === 'PATCH');
  assert.equal(upload.path, '/assets/v1/assets/777');
  assert.deepEqual(upload.request, { assetId: 777, assetType: 'Place', published: false });
  assert.equal(
    upload.sha256,
    createHash('sha256').update(readFileSync('baseplate.rbxlx')).digest('hex'),
    'the file Roblox got is the file the tab loaded',
  );

  // A save whose answer is lost on the way: the page does not say Roblox refused, and says what to look at first.
  await press('OK');
  await press('Save to Roblox');
  await press('Save');
  await tab.until(
    'document.getElementById("sync").textContent.includes("OK")',
    'the page says how the second save went',
  );
  const doubt = await bar();
  assert.match(doubt, /^The save is in doubt: Roblox answered HTTP 502/);
  assert.match(doubt, /may or may not have its new version/);
  assert.match(doubt, /look at its versions on Roblox before saving again\.OK$/);
  await keep('sync-3');
  await press('OK');

  // Another site's page (the browser says where a request comes from), and a request under another host name, get nothing.
  const foreign = await fetch(origin + '/sync/save', {
    method: 'POST',
    headers: { origin: 'https://example.com' },
    body: readFileSync('baseplate.rbxlx'),
  });
  assert.equal(foreign.status, 403);
  const uploads = asked().filter((request) => request.method === 'PATCH').length;
  assert.equal(uploads, 2, 'a page from elsewhere saved to Roblox');
  // A name that is not this server's (another site's name pointed at this machine) gets nothing.
  assert.equal(await plain('/sync', { host: 'evil.example' }), 403);
  assert.equal(await plain('/sync', { host: new URL(origin).host }), 200);
  // Another site can send its visitor here, to the page; it cannot fetch from here itself, pulls included.
  const there = new URL(origin).host;
  assert.equal(
    await plain('/sync/place?id=777', {
      host: there,
      'sec-fetch-site': 'cross-site',
      'sec-fetch-mode': 'no-cors',
      'sec-fetch-dest': 'image',
    }),
    403,
  );
  assert.equal(
    await plain('/?play', {
      host: there,
      'sec-fetch-site': 'cross-site',
      'sec-fetch-mode': 'navigate',
      'sec-fetch-dest': 'document',
    }),
    200,
  );
  assert.equal(
    await plain('/sync/place?id=777', {
      host: there,
      'sec-fetch-site': 'cross-site',
      'sec-fetch-mode': 'navigate',
      'sec-fetch-dest': 'document',
    }),
    403,
  );
  assert.equal(
    asked().filter((request) => request.path === '/asset-delivery-api/v1/assetId/777').length,
    1,
    'another site made the server pull the place',
  );
  assert.equal(
    await read('document.getElementById("out").textContent'),
    '',
    'the page reported a failure',
  );
  assert.deepEqual(complaints, [], 'the page or the browser complained');
  console.log(JSON.stringify({ origin, firstFrameMs: first, drawn, roblox: asked() }, null, 1));
  console.log('PASS sync');
} catch (e) {
  failed = e;
  console.log('FAIL sync:', e.message);
}
await tab.close();
process.exitCode = failed ? 1 : 0;

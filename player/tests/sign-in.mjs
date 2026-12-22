import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

// CITY_CONTROL runs the same steps against a real adapter, with Roblox replaced by the preload.
const adapter = process.env.CITY_CONTROL;

const tab = await openTab({
  node: adapter ? ['--import', resolve('../player/tests/sign-in.preload.mjs')] : [],
  env: {
    ADDON: '../player',
    WORLD: resolve('baseplate.rbxlx'),
    CITY_CONTROL: adapter || resolve('../player/tests/sign-in.adapter.mjs'),
  },
});
try {
  const { read, until } = tab;
  const button = 'document.querySelector(\'a[href="/auth/roblox/start"]\')';
  const profile = "document.querySelector('#planner .profile b')";
  await until(`!!${button}`, 'start screen');
  assert.equal(await read(`${button}.innerText`), 'Sign in with Roblox');
  assert.equal(await read("document.querySelector('canvas,#planner')"), null, 'no game yet');
  for (const width of [1280, 390]) {
    await tab.send('Emulation.setDeviceMetricsOverride', {
      width,
      height: 720,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await wait(300);
    assert(
      await read(
        `{const box=${button}.getBoundingClientRect();box.bottom<=innerHeight&&box.left>=0&&document.documentElement.scrollWidth<=innerWidth}`,
      ),
      'fits at ' + width,
    );
    await tab.keep('start-' + width);
  }
  await tab.send('Emulation.clearDeviceMetricsOverride');

  await read(`${button}.click()`);
  await until(
    "document.querySelector('[role=alert]')?.innerText==='Sign-in failed'",
    'refused sign-in',
  );
  await tab.keep('start-failed');

  async function live(status) {
    await read(
      `window.liveStatus=0;fetch('/api/turn',{method:'POST',headers:{'Content-Type':'application/json','X-Banana-Workflow':'1'},body:'{"action":"live"}'}).then(({status})=>{liveStatus=status})`,
    );
    await until(`window.liveStatus===${status}`, `live work answers ${status}`);
  }
  await live(401);
  await read(`${button}.click()`);
  await until(`${profile}?.innerText==='builderman'`, 'signed in');
  assert.equal(await read('location.search'), '?play&user=156');
  assert.equal(await read('document.cookie'), '');
  await live(200);
  await tab.playable();
  await wait(400);
  assert(
    await read(`{
      const row=document.querySelector('#planner .profile-row').getBoundingClientRect();
      [...document.querySelectorAll('#planner .profile-row > *')].every(({offsetWidth,...rest},i,all)=>{
        const box=all[i].getBoundingClientRect(); return box.left>=row.left && box.right<=row.right+1;
      })
    }`),
    'the row fits',
  );
  await tab.keep('signed-in');

  // The session ends elsewhere while the editor is open: what is sent survives signing in again.
  const field = "document.querySelector('#planner .prompt textarea')";
  await tab.send('Network.clearBrowserCookies');
  await read(`${field}.focus()`);
  await tab.send('Input.insertText', { text: 'A garden race' });
  await read("document.querySelector('#planner .go').click()");
  await until(`performance.now()<5000&&${field}?.value==='A garden race'`, 'draft kept');
  await until(`${profile}?.innerText==='builderman'`, 'signed in again');

  await read("document.querySelector('#planner .sign-out').click()");
  await until(`!!${button}`, 'signed out');
  await live(401);
  assert.deepEqual(
    tab.complaints.filter((line) => !/401/.test(line)),
    [],
  );
  console.log(
    'PASS start screen, refused sign-in, identity, kept draft, hidden session and sign-out',
  );
} finally {
  await tab.close();
}

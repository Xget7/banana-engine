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
  const button = "document.querySelector('#planner .roblox-sign-in')";
  const profile = "document.querySelector('#planner .profile b')";
  await until(`!!${button}`, 'sign-in button');
  await wait(400);
  await tab.keep('sign-in');
  assert.equal(await read(`${button}.innerText`), 'Sign in with Roblox');

  await read(`${button}.click()`);
  await until(
    "document.querySelector('#planner footer [role=alert]')?.innerText==='Sign-in failed'",
    'forged state refused',
  );
  await wait(400);
  await tab.keep('sign-in-failed');

  async function live(status) {
    await read(
      `window.liveStatus=0;fetch('/api/turn',{method:'POST',headers:{'Content-Type':'application/json','X-Banana-Workflow':'1'},body:'{"action":"live"}'}).then(({status})=>{liveStatus=status})`,
    );
    await until(`window.liveStatus===${status}`, `live work answers ${status}`);
  }
  await live(401);
  const field = "document.querySelector('#planner .prompt textarea')";
  await read(`${field}.focus()`);
  await tab.send('Input.insertText', { text: 'A garden race' });
  await read("document.querySelector('#planner .go').click()");
  await until(`${profile}?.innerText==='builderman'`, 'signed in');
  assert.equal(await read('location.search'), '?play&user=156');
  assert.equal(await read('document.cookie'), '');
  assert.equal(await read(`${field}.value`), 'A garden race');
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

  await read("document.querySelector('#planner .sign-out').click()");
  await until(`!!${button}`, 'signed out');
  await live(401);
  assert.deepEqual(
    tab.complaints.filter((line) => !/401/.test(line)),
    [],
  );
  console.log('PASS refused sign-in, kept draft, identity, hidden session and sign-out');
} finally {
  await tab.close();
}

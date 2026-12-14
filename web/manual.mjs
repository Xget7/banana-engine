// The page a person opens to play (`?play`, served by `run.mjs play --serve`), in headless Chrome: `node manual.mjs`.
// It reports nothing by itself, so this watches it from outside through the browser's debugging port (tab.mjs): waits
// for settled content, walks with a real W, drags with the right button, and keeps what the window showed before and
// after in ../out/tab/manual-1.png and manual-2.png. It fails on anything the page or the browser complained of.
// Until the initial content settles the page shows progress; a page that fails takes that away to show why.
import { strict as assert } from 'node:assert';
import { openTab, wait } from './tab.mjs';

// Each time the loading screen shows or hides, watched from the page's first moment: whether it is hidden after.
const loading = `new MutationObserver(changes=>{for(const change of changes)if(change.target.id==='joining'){
  (window.loadingSeen??=[]).push(change.oldValue===null);
  if(change.oldValue===null)window.atHide=window.rookLoad?.atReady
 }})
 .observe(document,{subtree:true,attributes:true,attributeFilter:['hidden'],attributeOldValue:true})`;
let failed, tab;
try {
  tab = await openTab({ early: [loading] });
  const { origin, send, read, keep, picture, complaints } = tab;
  const first = await tab.firstFrame();
  await tab.playable();
  const shown = {
    atHide: await read('window.atHide'),
    seen: await read('window.loadingSeen'),
    hidden: await read('document.getElementById("joining")?.hidden'),
    said: await read('document.getElementById("joining")?.textContent'),
  };
  // The first scene after readiness must already be drawn.
  const state = () =>
    read(
      '({canvas:[document.querySelector("canvas").width,document.querySelector("canvas").height],window:[innerWidth,innerHeight],fill:document.documentElement.className,cursor:document.querySelector("canvas").style.cursor})',
    );
  const before = { ...(await state()), picture: await picture() };
  await keep('manual-1');
  const key = (type, code, key, windowsVirtualKeyCode) =>
    send('Input.dispatchKeyEvent', { type, code, key, windowsVirtualKeyCode });
  const mouse = (type, x, y, more = {}) =>
    send('Input.dispatchMouseEvent', { type, x, y, ...more });
  await key('keyDown', 'KeyW', 'w', 87);
  await wait(2000);
  await key('keyUp', 'KeyW', 'w', 87);
  await mouse('mouseMoved', 640, 400);
  await mouse('mousePressed', 640, 400, { button: 'right', buttons: 2, clickCount: 1 });
  for (let i = 1; i <= 24; i++) {
    await mouse('mouseMoved', 640 + 10 * i, 400, { button: 'right', buttons: 2 });
    await wait(16);
  }
  await mouse('mouseReleased', 880, 400, { button: 'right', clickCount: 1 });
  await wait(1000);
  const after = {
    ...(await state()),
    picture: await picture(),
    said: await read('document.getElementById("out").textContent'),
  };
  await keep('manual-2');
  // Without a key this server can save nothing, so the page offers nothing.
  const offers = !(await read('document.getElementById("sync").hidden'));
  await tab.close();
  tab = null;
  // A place id that is not one: the page fails before its first frame.
  tab = await openTab({ query: 'play&place=abc', early: [loading] });
  await tab.until(
    'document.getElementById("out").textContent.includes("failure")',
    'the page says it failed',
  );
  const failing = {
    seen: await tab.read('window.loadingSeen'),
    said: await tab.read('document.getElementById("out").textContent'),
  };
  await tab.keep('manual-failed');
  console.log(
    JSON.stringify(
      { origin, firstFrameMs: first, loading: shown, before, after, complaints, failing },
      null,
      1,
    ),
  );
  assert.equal(shown.seen?.[0], false, 'the page never said the game was loading');
  assert.deepEqual(shown.seen, [false, true], 'the loading screen should open and close once');
  assert.equal(shown.atHide.pending, 0, 'content was pending at release');
  assert.equal(shown.atHide.completed + shown.atHide.cancelled, shown.atHide.requested);
  assert(
    shown.atHide.readyMs > shown.atHide.idleMs && shown.atHide.idleMs >= shown.atHide.firstFrameMs,
    'release must follow an idle frame',
  );
  assert.equal(shown.hidden, true, 'the loading screen is still there');
  assert.match(shown.said, /Loading/, 'the loading screen does not say what it waits for');
  assert.deepEqual(before.canvas, before.window, 'the canvas fills the window');
  assert(before.picture[0] > 1000, 'the picture is not flat');
  assert.notEqual(
    before.picture[1],
    after.picture[1],
    'the picture changed after a walk and a drag',
  );
  assert.equal(after.said, '', 'the page reported a failure');
  assert.equal(offers, false, 'the page offers a save it cannot make');
  assert.deepEqual(complaints, [], 'the page or the browser complained');
  assert.match(failing.said, /not a Roblox place id/, 'the failed page does not say why');
  assert.deepEqual(failing.seen, [false, true], 'the loading screen stayed over the failure');
  console.log('PASS manual');
} catch (e) {
  failed = e;
  console.log('FAIL manual:', e.message);
}
await tab?.close();
process.exitCode = failed ? 1 : 0;

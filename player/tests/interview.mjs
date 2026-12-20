// Exercise the real command bar without provider credentials or paid calls.
import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const tab = await openTab({
  env: { ADDON: '../player', WORLD: resolve('baseplate.rbxlx'), RELAY_REPLAY: '1' },
  early: [
    `
 const nativeFetch=window.fetch;
 window.requests=[];
 window.fetch=async (url,opts)=>{
   if(url!=='/api/turn')return nativeFetch(url,opts);
   const request=JSON.parse(opts.body);
   requests.push(request);
   if(request.action==='open')return Response.json({live:!window.manual});
   if(request.message==='wait'){
     return new Promise(resolve=>{window.release=()=>resolve(Response.json({move:'sketch',brief:'late',reply:''}))});
   }
   if(request.message==='fail')return Response.json({}, {status:502});
   if(request.previous)return Response.json({move:'sketch',brief:'Build a bench',reply:''});
   return Response.json({move:'ask',brief:'A park <img src=x>',reply:'What do players do?',description:'The first activity gives players a reason to explore the park.'});
 };
 window.el=selector=>document.querySelector('#planner '+selector);
 `,
  ],
});
const { read, until, send } = tab;
const click = (s) => read('el(' + JSON.stringify(s) + ').click()');
const turn = async (message) => {
  await read("el('textarea').value=" + JSON.stringify(message) + ";el('form').requestSubmit()");
  await until("!el('textarea').readOnly", 'interview response');
};
try {
  await tab.playable();
  assert.equal(await read('requests.length'), 0);
  assert.equal(await read("el('form').dataset.interview"), 'idea');
  assert.ok(
    await read("el('input').hidden && !el('textarea').hidden && !el('.idea-close, .idea-new')"),
  );
  assert.equal(await read("el('.example-scene')"), null);
  await tab.keep('ba61-idea');
  await read("el('textarea').value='An island with'; el('textarea').selectionStart=14");
  await click('.visuals');
  await until("document.activeElement===el('.visual-options input')", 'focus gallery search');
  await send('Input.insertText', { text: 'tree' });
  await until("document.querySelectorAll('.scene-pick').length===1", 'filter props');
  await send('Input.dispatchKeyEvent', {
    type: 'keyDown',
    key: 'Enter',
    code: 'Enter',
    windowsVirtualKeyCode: 13,
  });
  await send('Input.dispatchKeyEvent', {
    type: 'keyUp',
    key: 'Enter',
    code: 'Enter',
    windowsVirtualKeyCode: 13,
  });
  await until(
    "!el('.visual-options') && el('textarea').value==='An island with potted tree'",
    'insert a prop without sending',
  );
  assert.equal(await read('requests.length'), 0);
  await send('Emulation.setDeviceMetricsOverride', {
    width: 320,
    height: 568,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await until(
    "document.querySelector('#planner').classList.contains('folded')",
    'narrow workspace',
  );
  await click('.visuals');
  await wait(240);
  assert(
    await read(`{
    const panel=el('.visual-options');
    const box=panel.getBoundingClientRect();
    box.left>=0 && box.right<=innerWidth && box.top>=0 && box.bottom<innerHeight && panel.scrollWidth<=panel.clientWidth
  }`),
  );
  assert(
    await read(`{
    const panel=el('.visual-options').getBoundingClientRect();
    document.elementFromPoint(panel.left + 8, innerHeight / 2).closest('.visual-options') !== null
  }`),
    'the folded rail must stay behind the gallery',
  );
  await tab.keep('hud-small');
  await send('Input.dispatchKeyEvent', {
    type: 'keyDown',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await send('Input.dispatchKeyEvent', {
    type: 'keyUp',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await until(
    "!el('.visual-options') && document.activeElement===el('textarea')",
    'dismiss gallery',
  );
  assert.equal(await read("el('textarea').value"), 'An island with potted tree');
  await click('.visuals');
  await until("!!el('.visual-options [data-do=models]')", 'open gallery');
  await click('.visual-options [data-do=models]');
  await until(
    "document.querySelector('#models').open && !el('.visual-options')",
    'open model importer',
    3000,
  );
  await read("document.querySelector('#models').open=false");
  await send('Emulation.clearDeviceMetricsOverride', {});
  await until(
    "!document.querySelector('#planner').classList.contains('folded')",
    'desktop workspace',
  );

  await click('.example-toggle');
  await until("!!el('.example-scene')", 'open example');
  await read("el('textarea').value='Build a bench'");
  const scene = () =>
    read(`{
    const canvas = el('.example-scene canvas');
    const copy = canvas.cloneNode();
    copy.getContext('2d').drawImage(canvas, 0, 0);
    copy.toDataURL()
  }`);
  const before = await scene();
  await click('.example-line button');
  await until("el('.example-line').textContent.includes('Play again')", 'bridge');
  await tab.keep('ba61-bridge');
  const bridge = await scene();
  assert.notEqual(bridge, before);
  await click('.example-line button');
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
  });
  await click('.example-line button:last-child');
  await until("el('.example-line').textContent.includes('Play again')", 'flight');
  assert.notEqual(await scene(), bridge);
  assert.equal(await read("el('textarea').value"), 'Build a bench');
  assert.equal(await read('requests.length'), 0);
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  await send('Emulation.setEmulatedMedia', { features: [] });
  await read("el('textarea').value='wait';el('form').requestSubmit()");
  await until("typeof window.release==='function'", 'initial request');
  await click('.idea-close');
  await read('release();delete window.release;requests.length=0');
  await until(
    "el('form').dataset.interview==='idea' && !el('textarea').readOnly",
    'initial cancel',
  );
  assert.equal(await read("el('textarea').value"), 'wait');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  await send('Page.reload', {});
  await until("window.el && !!el('.example-toggle')", 'reset');
  await tab.playable();
  await turn('Build a bench');
  assert.deepEqual(await read('requests'), [
    { action: 'open' },
    { action: 'reply', message: 'Build a bench', previous: null },
  ]);
  assert.equal(await read("el('.roster').childElementCount"), 0);
  assert.equal(await read("el('form').dataset.interview"), 'question');
  await click('.idea-undo');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  await read('requests.length=0');
  assert.equal(await read("getComputedStyle(el('.go')).backgroundColor"), 'rgb(0, 85, 255)');
  assert.equal(await read("getComputedStyle(el('.go')).color"), 'rgb(255, 255, 255)');
  assert.match(await read("getComputedStyle(el('form')).backdropFilter"), /blur/);
  assert.equal(await read("el('.idea-heading').textContent"), 'What’s your game idea?');
  const hierarchy = async () =>
    assert.ok(
      await read(`{
    const heading=el('h2.idea-heading'), copy=el('.idea-description, .idea-brief');
    const title=heading.getBoundingClientRect(), description=copy.getBoundingClientRect();
    const actions=el('.idea-actions').getBoundingClientRect();
    description.top>=title.bottom+7 && parseFloat(getComputedStyle(heading).fontSize)>parseFloat(getComputedStyle(copy).fontSize) &&
    (title.right<=actions.left||title.top>=actions.bottom) && el('form').scrollWidth<=el('form').clientWidth
  }`),
    );
  const message = 'A park game. ' + 'long answer '.repeat(100).trim();
  await turn(message);
  assert.equal(await read('requests.at(-1).message'), message);
  assert.equal(await read("el('.idea-brief')"), null);
  assert.equal(
    await read("el('.idea-description').textContent"),
    'The first activity gives players a reason to explore the park.',
  );
  assert.ok(
    await read(
      "!el('.emblem').offsetWidth && !el('.immerse').offsetWidth && el('.go').offsetWidth>0",
    ),
  );
  const position = () => read("el('form').getBoundingClientRect().left");
  const left = await position();
  const grip = await read("el('.idea-heading button').getBoundingClientRect().toJSON()");
  const drag = (type, dx, buttons) =>
    send('Input.dispatchMouseEvent', {
      type,
      x: grip.x + 16 + dx,
      y: grip.y + 10,
      button: 'left',
      buttons,
      clickCount: 1,
    });
  await drag('mousePressed', 0, 1);
  await drag('mouseMoved', -32, 1);
  await drag('mouseReleased', -32, 0);
  assert.equal(await position(), left - 32);
  await read("el('.idea-heading button').focus()");
  const press = async (key) => {
    for (const type of ['keyDown', 'keyUp'])
      await send('Input.dispatchKeyEvent', { type, key, code: key });
  };
  await press('Home');
  await press('ArrowLeft');
  assert.equal(await position(), left - 12);
  await press('Home');
  assert.equal(await position(), left);
  await press('F8');
  assert.equal(await read("el('form').offsetWidth"), 0);
  await press('Escape');
  assert.equal(await position(), left);

  assert.equal(await read("el('.idea-heading').textContent"), 'What do players do?');
  assert.equal(await read("el('.idea-skip, .idea-keep')"), null);
  assert.deepEqual(
    await read("Array.from(el('.idea-actions').children,b=>b.getAttribute('aria-label'))"),
    ['Undo', 'Edit brief', 'Close'],
  );
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'A park <img src=x>');
  await hierarchy();
  await turn('skip');
  assert.equal(await read("el('.idea-heading').textContent"), 'Game brief');
  assert.equal(await read("el('.idea-description')"), null);
  assert.equal(await read("el('.idea-brief img')"), null);
  assert.equal(await read("el('.idea-brief').textContent"), 'A park <img src=x>');
  await click('.idea-undo');
  await turn('Build a bench');
  assert.equal(await read('requests.at(-1).previous.reply'), 'What do players do?');
  assert.equal(await read("el('.idea-brief').textContent"), 'Build a bench');
  assert.equal(await read("el('.roster').childElementCount"), 0);
  await click('.idea-edit');
  await turn('A shared park');
  assert.equal(await read('requests.length'), 2);
  await turn('fail');
  assert.equal(await read("el('textarea').value"), 'fail');
  assert.equal(await read("el('.idea-brief').textContent"), 'A shared park');
  await read("el('textarea').value='wait';el('form').requestSubmit()");
  await click('.idea-close');
  await read('release()');
  await click('.idea-toggle');
  await until("!el('textarea').readOnly", 'resume');
  assert.equal(await read("el('.idea-brief').textContent"), 'A shared park');
  assert.equal(await read("el('.idea-new')"), null);
  for (const width of [320, 390, 768, 1280]) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: 650,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await until(
      "document.querySelector('#planner').classList.contains('folded')===matchMedia('(max-width:920px)').matches",
      'rail responsive',
    );
    await wait(120);
    await hierarchy();
    assert.ok(
      await read(
        "el('form').scrollWidth<=el('form').clientWidth && el('.idea-card').getBoundingClientRect().top>0",
      ),
      'card width ' + width,
    );
    assert.ok(
      await read(
        "getComputedStyle(el('form')).visibility==='visible' && el('aside').getBoundingClientRect().right <= el('form').getBoundingClientRect().left",
      ),
      'rail width ' + width,
    );
  }
  await read(
    "el('textarea').value='long '.repeat(900);el('textarea').dispatchEvent(new Event('input',{bubbles:true}))",
  );
  await wait(160);
  assert.ok(
    await read(
      "el('form').getBoundingClientRect().top>=0 && el('.go').getBoundingClientRect().bottom<=innerHeight",
    ),
  );
  await click('.idea-close');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'A shared park');
  assert.equal(await read("el('input').hidden"), false);
  await read("el('input').value='A mall obby';el('form').requestSubmit()");
  await until("el('textarea').value==='A mall obby' && !el('textarea').readOnly", 'unsent idea');
  assert.deepEqual(await read('requests.at(-1)'), { action: 'open' });
  await click('.idea-close');
  await send('Page.reload', {});
  await until("window.el && el('.idea-toggle')?.textContent==='Game brief'", 'brief after reload');
  await tab.playable();
  await read('window.manual=true');
  await click('.idea-toggle');
  await until("el('textarea').value==='A shared park'", 'manual editor');
  await turn('Edited locally');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'Edited locally');
  assert.equal(await read("el('.roster').childElementCount"), 0);
  await read("sessionStorage.removeItem('banana.game-brief.v1')");
  await send('Page.reload', {});
  await until("window.el && !!el('.example-toggle')", 'new interview');
  await tab.playable();
  await read('window.manual=true');
  await turn('Build a bench');
  assert.deepEqual(await read('requests'), [{ action: 'open' }]);
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'Build a bench');
  assert.ok(await read("el('textarea').hidden && !el('input').hidden"));
  assert.equal(await read("el('.roster').childElementCount"), 0);
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS first idea, playable example, offline fallback, heading order, top-right actions, long reply, safe text, undo, retry, cancellation, widths and auto-save',
  );
} finally {
  await tab.close();
}

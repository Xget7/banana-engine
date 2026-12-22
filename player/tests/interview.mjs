// Exercise the real command bar without provider credentials or paid calls.
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';
import { confirmBuild, reviewBuild, watchWorkerCard } from './build-plan.mjs';

const tab = await openTab({
  env: {
    WORKER_CARD_TEST: '1',
    ADDON: '../player',
    CITY_CONTROL: '',
    WORLD: resolve('baseplate.rbxlx'),
    RELAY_REPLAY: '1',
  },
  early: [
    watchWorkerCard,
    `
 const nativeFetch=window.fetch;
 window.requests=[];
 window.fetch=async (url,opts)=>{
   if(url!=='/api/turn')return nativeFetch(url,opts);
   const request=JSON.parse(opts.body);
   requests.push(request);
   if(request.action==='open')return Response.json({live:!window.manual});
   if(request.action==='resume'){
     window.resumeMethod=opts.method;
     window.sentAt=request.token==='0'.repeat(32)?'invalid':Date.now()-120000;
     return Response.json({
       message:'A garden race',sentAt,
       response:{move:'ask',brief:'Race through a garden.',reply:'Where is the finish line?',
         description:'The finish line sets the destination for every racer.'}
     });
   }
   if(request.message==='By the pond')return Response.json({move:'sketch',brief:'Race through a garden to the pond.',reply:''});
   if(request.message==='wait'){
     return new Promise(resolve=>{window.release=()=>resolve(Response.json({move:'sketch',brief:'late',reply:''}))});
   }
   if(window.failReply||request.message==='fail')return Response.json({}, {status:502});
   if(request.previous)return Response.json({move:'sketch',brief:'Build a bench',reply:''});
   if(request.message==='Build a bench')return Response.json({move:'ask',brief:'Build a bench',reply:'What can players do at the bench?',description:'How players use it will shape where it belongs and what happens when they sit down.'});
   return Response.json({move:'ask',brief:'A park <img src=x>',reply:'What should players get to try when they first enter the park?',description:'That first activity decides where players arrive and what they see as soon as they step into the park.',example:'Players hop on a bike and race to the fountain.'});
 };
 window.el=selector=>document.querySelector('#planner '+selector);
 window.hotbarReachable=()=>{
   const canvas=document.querySelector('canvas'), box=canvas.getBoundingClientRect();
   return document.elementFromPoint(box.left+box.width/2,box.bottom-63)===canvas;
 };
 window.design=selector=>document.querySelector('#design-board')?.querySelector(selector);
 `,
  ],
});
const { read, until, send } = tab;
const click = (s) => read('el(' + JSON.stringify(s) + ').click()');
async function checkIntro(open = false) {
  assert.doesNotMatch(await read("el('form').innerText"), /\bbrief\b|Your game\b/i);
  assert.equal(await read("!!el('aside .first-game')"), open);
  assert.equal(await read("el('.roster').childElementCount"), 0);
  assert(await read("requests.every(r=>r.action==='open'||r.action==='reply')"));
}
const boardOpen = "document.querySelector('#design-board')?.matches(':modal')";
async function openDesign() {
  await sidebar('.design-link');
  await until(boardOpen, 'open Design');
}
async function closeDesign() {
  await read("design('.design-close').click()");
  await until(`!${boardOpen}`, 'close Design');
}
async function singleSurface() {
  assert(
    await read(`{
      const style=getComputedStyle(el('.prompt'));
      const field=el('.prompt textarea').getBoundingClientRect(), tools=el('.chat-drag').getBoundingClientRect();
      parseFloat(style.borderTopWidth)===0 && style.backgroundColor==='rgba(0, 0, 0, 0)' &&
        style.boxShadow==='none' && field.height>=40 && tools.height>0 && field.bottom<=tools.top &&
        el('.visuals').offsetWidth>0
    }`),
    'the field and its toolbar share one surface',
  );
}
async function checkSketch() {
  await until(
    "el('.prompt textarea').placeholder==='Ask the Interviewer' && !el('.prompt textarea').hidden",
    'chat ready',
  );
  assert.ok(
    await read(
      "!el('.idea-card')?.offsetHeight && !el('form :is(.idea-brief,.idea-edit,.idea-undo,.build-tools,.decisions)')",
    ),
  );
  assert.doesNotMatch(await read("el('form').innerText"), /Your game/i);
  await singleSurface();
  await fits('.prompt');
  await fits('.lift');
}
async function editDecision(before, after) {
  const count = await read('requests.length');
  assert.equal(await read("design('.decisions button span').innerText"), before);
  await read("design('.decisions button').click()");
  await until("document.activeElement===design('textarea')", 'focus decision');
  assert.equal(await read("design('textarea').value"), before);
  await read("design('textarea').select()");
  await send('Input.insertText', { text: after });
  await read("design('.design-save').click()");
  await until(
    `design('.decisions button span')?.innerText===${JSON.stringify(after)}`,
    'save decision',
  );
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), after);
  assert.equal(await read('requests.length'), count);
}
async function press(key, windowsVirtualKeyCode) {
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', { type, key, code: key, windowsVirtualKeyCode });
}
async function draft(text) {
  await read("el('.prompt :is(textarea,input):not([hidden])').select()");
  await send('Input.insertText', { text });
}
async function canSend() {
  await until(
    `{
      const button=el('.go'), style=getComputedStyle(button);
      !button.disabled && style.backgroundColor==='rgb(255, 255, 255)' &&
        style.color==='rgb(21, 22, 24)' && style.opacity==='1'
    }`,
    'enabled white send button with dark ink',
    3000,
  );
}
async function emptyDraft() {
  assert(await read("el('.go').disabled"));
  await draft('   ');
  assert(await read("el('.go').disabled"));
  await until(
    "getComputedStyle(el('.go')).backgroundColor!=='rgb(255, 255, 255)'",
    'muted send button',
    3000,
  );
  await press('Enter', 13);
}
async function fits(selector) {
  await until(
    `{
    const panel=el(${JSON.stringify(selector)});
    const box=panel.getBoundingClientRect();
    box.width>0 && box.left>=0 && box.right<=innerWidth && box.top>=0 && box.bottom<=innerHeight && panel.scrollWidth<=panel.clientWidth
  }`,
    selector + ' fits the viewport',
    3000,
  );
}
async function failedIdeaLayout() {
  await fits('form');
  assert.equal(await read("el('textarea').value"), 'Build a bench');
  assert.equal(await read("el('.idea-copy [role=alert]').innerText"), 'Couldn’t send your idea.');
  assert(
    await read(`{
      const alert=el('.idea-copy [role=alert]'), field=el('.prompt').getBoundingClientRect();
      const tools=el('.chat-drag').getBoundingClientRect();
      !el('.idea-heading').offsetHeight && alert.clientHeight>0 && alert.scrollHeight<=alert.clientHeight &&
        alert.getBoundingClientRect().bottom<=field.top && field.bottom<=tools.top &&
        tools.height>0 && tools.bottom<=el('form').getBoundingClientRect().bottom &&
        hotbarReachable()
    }`),
    'only the error appears above the answer and toolbar',
  );
}
async function sidebar(selector) {
  if (await read("el('[data-do=toggle]').ariaExpanded==='false'")) await click('[data-do=toggle]');
  const target = `el('aside ${selector}')`;
  await read(`${target}.scrollIntoView({block:'nearest'})`);
  await until(
    `{
      const button=${target}, box=button.getBoundingClientRect();
      !button.disabled && button.contains(document.elementFromPoint(box.x+box.width/2,box.y+box.height/2))
    }`,
    `sidebar ${selector} is reachable`,
    3000,
  );
  await click(`aside ${selector}`);
}
async function choose(selector, label) {
  const buttons = `Array.from(document.querySelectorAll('${selector}'))`;
  const labels = await read(buttons + '.map(b=>b.textContent.trim())');
  assert(labels.includes(label), `${label} missing from ${labels.join(', ')}`);
  await read(`${buttons}[${labels.indexOf(label)}].click()`);
}
async function checkMotion(group) {
  assert.equal(await read("el('.visual-category[aria-pressed=true]').textContent"), group);
  const clips = "Array.from(document.querySelectorAll('.scene-pick video'))";
  const keys =
    group === 'Animations'
      ? ['wave', 'run', 'jump', 'dance']
      : ['sparks', 'portal', 'rain', 'fireflies'];
  const expected = keys.filter((name) =>
    existsSync(new URL('../../out/visuals/' + name + '.webm', import.meta.url)),
  ).length;
  if (process.env.CHECK_VISUALS === '1') assert.equal(expected, 4, 'preview assets for ' + group);
  assert.equal(await read("document.querySelectorAll('.scene-pick svg').length"), 0);
  await until(clips + '.length===' + expected, group + ' video count');
  if (!expected) return;
  const preference = (value) =>
    send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value }] });
  await preference('no-preference');
  await until(
    clips +
      '.every(clip=>clip.videoWidth===320 && clip.videoHeight===240 && !clip.paused && clip.muted && clip.loop && clip.currentTime>0.05)',
    group + ' native previews play',
    5000,
  );
  await preference('reduce');
  await until(clips + '.every(clip=>clip.paused)', group + ' previews honor reduced motion', 3000);
  const frames = await read(clips + '.map(clip=>clip.currentTime)');
  await wait(175);
  assert.deepEqual(await read(clips + '.map(clip=>clip.currentTime)'), frames);
  await send('Emulation.setEmulatedMedia', { features: [] });
  await until(clips + '.every(clip=>!clip.paused)', group + ' resumes playback');
}
async function chatLayout() {
  await fits('.chat-history');
  await fits('.lift');
  await fits('.prompt');
  await until(
    `{
      const arrow=el('.lift').getBoundingClientRect(), history=el('.chat-history').getBoundingClientRect();
      const form=el('form').getBoundingClientRect();
      history.height>0 && arrow.bottom <= history.top && history.bottom <= form.top &&
        Math.abs(history.left-form.left)<2 && Math.abs(history.right-form.right)<2 &&
        Math.abs(arrow.x+arrow.width/2-form.x-form.width/2)<2
    }`,
    'the transcript aligns with the composer and sits below the collapse control',
    3000,
  );
  assert(
    await read(`Array.from(el('.chat-history').querySelectorAll('.creator-message')).every(row=>{
      const avatar=row.querySelector('.avatar').getBoundingClientRect();
      const message=row.querySelector('p').getBoundingClientRect();
      const time=row.querySelector('time[datetime]');
      return avatar.width>0 && avatar.right<=message.left && message.right<=time.getBoundingClientRect().left &&
        time.offsetWidth>0 && time.innerText.trim().length>0 && Number.isFinite(Date.parse(time.dateTime));
    })`),
    'the avatar, creator message and timestamp fit in a row',
  );
  assert(
    await read(`{
      const field=el('.prompt :is(textarea,input):not([hidden])'), box=field.getBoundingClientRect();
      document.elementFromPoint(box.left+box.width/2,box.top+box.height/2)===field &&
        hotbarReachable()
    }`),
    'the open conversation leaves the input and native hotbar reachable',
  );
}
async function previews() {
  await click('.visuals');
  const labels = () =>
    read("Array.from(document.querySelectorAll('.scene-pick'), b=>b.textContent.trim())");
  const animations = await labels();
  await checkMotion('Animations');
  await choose('.visual-category', 'Effects');
  const effects = await labels();
  await checkMotion('Effects');
  assert.notDeepEqual(effects, animations);
  await choose('.visual-category', 'Props');
  if (process.env.CHECK_VISUALS === '1')
    await until(
      "Array.from(document.querySelectorAll('.scene-pick img')).filter(el=>el.naturalWidth===320).length===4",
      'rendered prop images',
    );
  assert.equal((await labels()).length, 4);
  await choose('.visual-category', 'Animations');
  assert.deepEqual(await labels(), animations);
  await click('.scene-pick');
  await until("!el('.visual-options')", 'insert animation', 3000);
  await canSend();
  await click('.visuals');
  await choose('.visual-category', 'Effects');
  await click('.scene-pick');
  await until("!el('.visual-options')", 'insert effect', 3000);
  assert.equal(
    await read("el('textarea').value.trim().toLowerCase()"),
    (animations[0] + ' ' + effects[0]).toLowerCase(),
  );
  assert.equal(await read('requests.length'), 0);
}
const turn = async (message) => {
  await draft(message);
  await click('.go');
  await until("!el('textarea').readOnly", 'interview response');
};
async function resumeInterview() {
  const unavailable = '0'.repeat(32);
  const token = '0123456789abcdef0123456789abcdef';
  await read(`sessionStorage.removeItem('banana.game-brief.v1');
    history.replaceState(null,'','#interview=${unavailable}')`);
  await send('Page.reload');
  await until(
    "window.el && el('form')?.dataset.interview==='error'",
    'reject an invalid timestamp',
  );
  await tab.playable();
  assert.deepEqual(await read('requests'), [{ action: 'resume', token: unavailable }]);
  assert.equal(
    await read("el('.idea-copy [role=alert]').innerText"),
    'This interview is unavailable.',
  );
  assert.equal(await read("el('.chat-history,.idea-brief')"), null);
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  await draft('A new game');
  await canSend();
  assert.equal(await read("el('form').dataset.interview"), 'idea');
  await read(`history.replaceState(null,'','#interview=${token}')`);
  await send('Page.reload');
  await until(
    "window.el && el('form')?.dataset.interview==='question'",
    'resume the original question',
  );
  await tab.playable();
  assert.equal(await read('location.hash'), '');
  assert.equal(await read('resumeMethod'), 'POST');
  assert.deepEqual(await read('requests'), [{ action: 'resume', token }]);
  await chatLayout();
  assert.equal(await read("el('.creator-message p').innerText"), 'A garden race');
  assert(await read("Date.parse(el('.creator-message time').dateTime)===sentAt"));
  assert.equal(await read("el('.idea-heading').innerText"), 'Where is the finish line?');
  assert.equal(await read("el('.idea-brief')"), null);
  assert.equal(await read("el('.reply-message')"), null);
  await turn('By the pond');
  await until("el('form').dataset.interview==='brief'", 'answer the resumed question');
  assert.deepEqual(await read('requests'), [
    { action: 'resume', token },
    {
      action: 'reply',
      previous: {
        move: 'ask',
        brief: 'Race through a garden.',
        reply: 'Where is the finish line?',
      },
      message: 'By the pond',
    },
  ]);
  await checkSketch();
  await openDesign();
  assert.equal(
    await read("design('.decisions button span').innerText"),
    'Race through a garden to the pond.',
  );
  await closeDesign();
  assert.equal(await read("el('.roster').childElementCount"), 0);
}
try {
  await tab.playable();
  assert.equal(await read('requests.length'), 0);
  assert.equal(await read("el('form').dataset.interview"), 'idea');
  await checkIntro(true);
  assert.equal(await read("el('.prompt textarea').placeholder"), 'What are we making?');
  assert.equal(await read("el('.prompt textarea').getAttribute('aria-label')"), 'Game idea');
  assert(await read("!el('aside .game-stages, aside .first-game ol')"));
  assert(await read(`!!el('aside .first-game button[data-do="interview"]')`));
  await until("el('aside .first-game img')?.naturalWidth>0", 'onboarding image');
  await fits('aside .first-game');
  assert.ok(
    await read("el('input').hidden && !el('textarea').hidden && !el('.idea-close, .idea-new')"),
  );
  assert(await read("!el('.example-toggle, .example-scene, .chat-history')"));
  assert.equal(await read("el('.chat-plus, .add-menu')"), null);
  assert(await read("!el('.lift') || el('.lift').disabled"));
  assert(await read("el('.chat-avatar').getBoundingClientRect().width<=32"));
  await tab.keep('ba61-idea');
  await emptyDraft();
  assert.equal(await read('requests.length'), 0);
  await previews();
  await draft('An island with');
  await canSend();
  await click('.visuals');
  await until("document.activeElement===el('.visual-options input')", 'focus gallery search');
  await send('Input.insertText', { text: 'tree' });
  await until("document.querySelectorAll('.scene-pick').length===1", 'filter props');
  await press('Enter', 13);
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
  await fits('.visual-options');
  assert(
    await read(`{
    const panel=el('.visual-options').getBoundingClientRect();
    document.elementFromPoint(panel.left + 8, panel.top+panel.height/2).closest('.visual-options') !== null
  }`),
    'the folded rail must stay behind the gallery',
  );
  assert(
    await read("el('.visual-options').scrollHeight <= el('.visual-options').clientHeight"),
    'all four animation labels fit at 320 by 568',
  );
  await tab.keep('hud-small');
  await press('Escape', 27);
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
  await press('Escape', 27);
  await until("!document.querySelector('#models').open", 'close gallery import', 3000);
  assert.equal(await read("el('textarea').value"), 'An island with potted tree');
  await sidebar('[data-do=models]');
  await until("document.querySelector('#models').open", 'open Import 3D from sidebar', 3000);
  await press('Escape', 27);
  await until("!document.querySelector('#models').open", 'close sidebar import', 3000);
  assert.equal(await read("el('textarea').value"), 'An island with potted tree');
  await sidebar('.tickets');
  const board = "document.querySelector('#ticket-board iframe')?.contentDocument";
  await until(
    `${board}?.querySelector('#editor')?.textContent==='Back to editor'`,
    'open To-do from sidebar',
  );
  await read(board + ".querySelector('#editor').click()");
  await until("!document.querySelector('#ticket-board')", 'return from To-do');
  assert.equal(await read("el('textarea').value"), 'An island with potted tree');
  await send('Emulation.clearDeviceMetricsOverride', {});
  await until(
    "!document.querySelector('#planner').classList.contains('folded')",
    'desktop workspace',
  );

  assert.equal(await read('requests.length'), 0);
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  await draft('wait');
  await press('Enter', 13);
  await until("typeof window.release==='function'", 'initial request');
  await fits('.pending-message');
  assert.equal(await read("el('.creator-message p').innerText"), 'wait');
  await checkIntro(true);
  assert(await read("el('.go').disabled"));
  await click('.idea-close');
  await read('release();delete window.release;requests.length=0');
  await until(
    "el('form').dataset.interview==='idea' && !el('textarea').readOnly",
    'initial cancel',
  );
  assert.equal(await read("el('textarea').value"), 'wait');
  await checkIntro(true);
  await canSend();
  assert(await read("!el('.lift') || el('.lift').disabled"));
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  await send('Page.reload', {});
  await until("window.el && el('form')?.dataset.interview==='idea'", 'reset');
  await tab.playable();
  await read('window.failReply=true');
  await turn('Build a bench');
  await until("el('form').dataset.interview==='error'", 'failed idea');
  await canSend();
  await failedIdeaLayout();
  await send('Emulation.setDeviceMetricsOverride', {
    width: 320,
    height: 568,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await until("document.querySelector('#planner').classList.contains('folded')", 'narrow error');
  await failedIdeaLayout();
  assert(
    await read(`{
      const warning=document.querySelector('#load-warning');
      const hidden=warning.hidden, text=warning.textContent;
      warning.textContent='Content incomplete, 2261 failed ×';
      warning.hidden=false;
      const box=warning.getBoundingClientRect();
      const visible=document.elementFromPoint(box.left+12,box.top+10)===warning;
      warning.hidden=hidden;
      warning.textContent=text;
      visible && box.top>=el('.game-actions').getBoundingClientRect().bottom &&
        box.bottom<el('form').getBoundingClientRect().top
    }`),
    'the content warning stays between the toolbar and the failed prompt',
  );
  await read('window.failReply=false');
  await click('.go');
  await until("el('form').dataset.interview==='question'", 'retry the original idea');
  assert.equal(await read("el('.idea-copy [role=alert]')"), null);
  await send('Emulation.clearDeviceMetricsOverride', {});
  await until("!document.querySelector('#planner').classList.contains('folded')", 'desktop reply');
  assert.deepEqual(await read('requests'), [
    { action: 'open' },
    { action: 'reply', message: 'Build a bench', previous: null },
    { action: 'reply', message: 'Build a bench', previous: null },
  ]);
  await checkIntro();
  await openDesign();
  assert.equal(await read("design('.design-summary').innerText"), 'Build a bench');
  assert.equal(await read("design('textarea, .decisions button, .build-tools')"), null);
  await closeDesign();
  assert.equal(await read("el('form').dataset.interview"), 'question');
  assert.equal(await read("el('.lift').ariaExpanded"), 'false');
  assert(await read("el('.go').disabled"));
  await draft('Race to the park');
  await click('.lift');
  await chatLayout();
  assert.equal(await read("el('.lift').ariaExpanded"), 'true');
  const history = await read("el('.chat-history').innerText");
  assert.equal(await read("el('.creator-message p').innerText"), 'Build a bench');
  assert.equal(await read("el('.reply-message, .pending-message, .chat-target')"), null);
  assert.equal(await read("el('.idea-heading').innerText"), 'What can players do at the bench?');
  assert.equal(await read("el('.idea-context').open"), false);
  assert.equal(await read("el('.idea-example')"), null);
  await singleSurface();
  assert.equal(await read("el('.go').getAttribute('aria-label')"), 'Send answer');
  await read("el('textarea').focus()");
  assert.doesNotMatch(history, /Race to the park/);
  await press('Escape', 27);
  await until("!el('.chat-history') && el('.lift').ariaExpanded==='false'", 'close history', 3000);
  assert.equal(await read("el('textarea').value"), 'Race to the park');
  await canSend();
  await click('.idea-undo');
  await checkIntro(true);
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), null);
  await read('requests.length=0');
  assert(await read("el('.go').disabled"));
  assert.match(await read("getComputedStyle(el('form')).backdropFilter"), /blur/);
  assert.equal(await read("el('.prompt textarea').placeholder"), 'What are we making?');
  const hierarchy = async () =>
    assert.ok(
      await read(`{
    const heading=el('h2.idea-heading'), copy=el('.idea-description');
    const title=heading.getBoundingClientRect(), description=copy.getBoundingClientRect();
    const actions=el('.idea-actions').getBoundingClientRect();
    description.top>=title.bottom+7 && parseFloat(getComputedStyle(heading).fontSize)>parseFloat(getComputedStyle(copy).fontSize) &&
    (title.right<=actions.left||title.top>=actions.bottom) && el('form').scrollWidth<=el('form').clientWidth
  }`),
    );
  const message = 'A park game. ' + 'long answer '.repeat(100).trim();
  await turn(message);
  await checkIntro();
  assert.equal(await read('requests.at(-1).message'), message);
  assert.equal(await read("el('.idea-brief')"), null);
  assert.equal(
    await read("el('.idea-description').textContent"),
    'That first activity decides where players arrive and what they see as soon as they step into the park.',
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
  await press('Home');
  await press('ArrowLeft');
  assert.equal(await position(), left - 12);
  await press('Home');
  assert.equal(await position(), left);
  await press('F8');
  assert.equal(await read("el('form').offsetWidth"), 0);
  await press('Escape');
  assert.equal(await position(), left);

  assert.equal(
    await read("el('.idea-heading').textContent"),
    'What should players get to try when they first enter the park?',
  );
  assert.equal(await read("el('.idea-skip, .idea-keep')"), null);
  assert.deepEqual(
    await read("Array.from(el('.idea-actions').children,b=>b.getAttribute('aria-label'))"),
    ['Undo', 'Close'],
  );
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'A park <img src=x>');
  assert.equal(await read("el('.idea-details [open]')"), null);
  await draft('My own park');
  await click('.idea-context summary');
  await until("el('.idea-context').open", 'show question context');
  await hierarchy();
  assert.equal(await read("el('.idea-example').open"), false);
  await read("el('.idea-example summary').focus()");
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', {
      type,
      key: 'Enter',
      code: 'Enter',
      windowsVirtualKeyCode: 13,
      text: type === 'keyDown' ? '\r' : '',
    });
  await until("el('.idea-example').open", 'example opens by keyboard', 2000);
  assert.equal(
    await read("el('.idea-example p').innerText"),
    'Players hop on a bike and race to the fountain.',
  );
  assert.equal(await read("el('.idea-context').open"), false);
  assert.ok(
    await read(`{
      const color=selector=>getComputedStyle(el(selector)).color;
      color('.idea-example summary')!==color('.idea-context summary') &&
      parseFloat(getComputedStyle(el('.idea-example p')).borderInlineStartWidth)===0
    }`),
    'only the open label is highlighted and its paragraph has no side stripe',
  );
  for (const height of [568, 316]) {
    await send('Emulation.setDeviceMetricsOverride', {
      width: 320,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await until(
      "document.querySelector('#planner').classList.contains('folded') && el('.go').offsetWidth>=44",
      'narrow reply controls',
    );
    await fits('.prompt');
    await until(
      `{
        const bounds=selector=>el(selector).getBoundingClientRect();
        const details=bounds('.idea-details'), reply=bounds('.prompt');
        details.height>0 && details.bottom<=reply.top && reply.bottom<=innerHeight-65 &&
          el('.idea-example summary').offsetHeight>=44 &&
          bounds('.chat-avatar').right<=bounds('.idea-actions').left &&
          getComputedStyle(el('[data-do="toggle"]')).visibility==='hidden'
      }`,
      'question details fit above the reply at height ' + height,
    );
  }
  await send('Emulation.clearDeviceMetricsOverride', {});
  await until(
    "!document.querySelector('#planner').classList.contains('folded')",
    'desktop question',
  );
  assert.equal(await read("el('textarea').value"), 'My own park');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'A park <img src=x>');
  assert.equal(await read('requests.length'), 1);
  await turn('skip');
  await checkIntro();
  await checkSketch();
  await openDesign();
  assert.equal(await read("design('.decisions img')"), null);
  assert.equal(await read("design('.decisions button span').innerText"), 'A park <img src=x>');
  await read("design('.idea-undo').click()");
  await until(`!${boardOpen}`, 'undo to the question');
  await checkIntro();
  assert.equal(await read("el('.idea-example').open"), false);
  await turn('Build a bench');
  assert.equal(await read("el('.idea-example')"), null);
  assert.equal(await read("'example' in requests.at(-1).previous"), false);
  assert.ok(!(await read("JSON.stringify(requests).includes('bike')")));
  assert.equal(
    await read('requests.at(-1).previous.reply'),
    'What should players get to try when they first enter the park?',
  );
  await checkIntro();
  await checkSketch();
  await draft('Keep my unsent question');
  await openDesign();
  assert.equal(await read("design('.build-tools')"), null);
  await editDecision('Build a bench', 'A shared park');
  await closeDesign();
  assert.equal(await read("el('.prompt textarea').value"), 'Keep my unsent question');
  await canSend();
  assert.equal(await read('requests.length'), 2);
  await turn('fail');
  assert.equal(await read('requests.at(-1).previous.brief'), 'A shared park');
  assert.equal(await read("el('.idea-copy [role=alert]').innerText"), 'Couldn’t send your answer.');
  assert.equal(await read("el('textarea').value"), 'fail');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'A shared park');
  assert(await read("!el('aside .versions, aside .revision')"));
  await draft('wait');
  assert.equal(await read("el('.idea-copy [role=alert]')"), null);
  await click('.go');
  await until("typeof window.release==='function'", 'follow-up request');
  await click('.idea-close');
  await read('release()');
  await click('.interviewer[data-do=interview]');
  await until("!el('textarea').readOnly", 'resume');
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'A shared park');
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
    await checkSketch();
    await click('.lift');
    await chatLayout();
    const history = await read("el('.chat-history').innerText");
    assert(history.includes(message));
    assert.match(history, /What should players get to try when they first enter the park\?/);
    assert.doesNotMatch(
      history,
      /\b(?:wait|fail|late|bike)\b|A shared park|Keep my unsent question|Your game/,
    );
    assert.ok(
      await read(`Array.from(el('.chat-history').querySelectorAll('.reply-message p'))
        .every(item=>item.innerText!=='Build a bench')`),
      'previous plans stay out of the conversation',
    );
    assert(
      await read(`{
      const panel=el('.chat-history');
      panel.scrollTop+panel.clientHeight >= panel.scrollHeight-1
    }`),
      'latest message visible at ' + width,
    );
    await click('.history-nav button:first-child');
    await until(
      "el('.chat-history').scrollTop===0 && !el('.history-nav button:last-child').disabled",
      'first message',
      3000,
    );
    await click('.history-nav button:last-child');
    await until("el('.history-nav button:last-child').disabled", 'latest message', 3000);
    await click('.lift');
    await until("!el('.chat-history')", 'collapse history', 3000);
    assert.ok(
      await read(
        "el('form').scrollWidth<=el('form').clientWidth && el('.prompt').getBoundingClientRect().top>0",
      ),
      'prompt width ' + width,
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
  await openDesign();
  assert.equal(await read("design('.build-tools')"), null);
  await closeDesign();
  await read("el('.prompt textarea').select()");
  await press('Backspace', 8);
  await openDesign();
  await until("!!design('.build-tools')", 'build tools available with no unsent edits');
  const requestsBeforeBuild = await read('requests.length');
  await read("design('.build-tools').click()");
  await until("document.activeElement===el('input')", 'focus build command');
  assert.equal(await read('requests.length'), requestsBeforeBuild);
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'A shared park');
  assert.equal(await read("el('input').hidden"), false);
  await checkIntro();
  await emptyDraft();
  await click('[data-do=menu]');
  await click('[data-do=pick][data-kind=tree]');
  await click('.lift');
  await fits('.chat-history');
  await press('Escape', 27);
  await until(
    "!el('.chat-history') && document.activeElement===el('input')",
    'focus build draft',
    3000,
  );
  assert.equal(await read("el('input').value"), 'Potted tree');
  await canSend();
  await draft('A mall obby');
  await canSend();
  await click('.go');
  await until("el('textarea').value==='A mall obby' && !el('textarea').readOnly", 'unsent idea');
  await checkSketch();
  await checkIntro();
  assert.deepEqual(await read('requests.at(-1)'), { action: 'open' });
  await openDesign();
  assert.equal(await read("design('.decisions button span').innerText"), 'A shared park');
  await closeDesign();
  assert.equal(await read("el('.prompt textarea').value"), 'A mall obby');
  await send('Page.reload', {});
  await until(
    "window.el && el('form')?.getAttribute('aria-label')==='Build'",
    'saved idea after reload',
  );
  await tab.playable();
  await checkIntro();
  assert(await read("!el('.lift') || el('.lift').disabled"));
  await openDesign();
  assert.equal(await read("design('.decisions button span').innerText"), 'A shared park');
  await closeDesign();
  await read('window.manual=true');
  await click('.interviewer[data-do=interview]');
  await until(boardOpen, 'offline editor opens Design');
  await editDecision('A shared park', 'Edited locally');
  await closeDesign();
  assert.deepEqual(await read('requests'), [{ action: 'open' }]);
  await checkIntro();
  await read("sessionStorage.removeItem('banana.game-brief.v1')");
  await send('Page.reload', {});
  await until("window.el && el('form')?.dataset.interview==='idea'", 'new interview');
  await tab.playable();
  await read('window.manual=true');
  await turn('Build a bench');
  assert.deepEqual(await read('requests'), [{ action: 'open' }]);
  assert.equal(await read("sessionStorage.getItem('banana.game-brief.v1')"), 'Build a bench');
  assert.ok(await read("el('textarea').hidden && !el('input').hidden"));
  await checkIntro();
  await click('[data-do=point]');
  const canvas = await read('document.querySelector("canvas").getBoundingClientRect().toJSON()');
  for (const type of ['mousePressed', 'mouseReleased'])
    await send('Input.dispatchMouseEvent', {
      type,
      x: canvas.left + canvas.width * 0.71,
      y: canvas.top + canvas.height * 0.57,
      button: 'left',
      clickCount: 1,
    });
  await until("el('.sites span').textContent==='1 point'", 'mark the baseplate');
  await send('Emulation.setDeviceMetricsOverride', {
    width: 320,
    height: 568,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await until("document.querySelector('#planner').classList.contains('folded')", 'narrow build');
  await reviewBuild(tab, 'Plant a tree', ['tree'], true);
  await confirmBuild(tab);
  await until("!!el('.roster .building')", 'the confirmed build starts');
  assert.equal(await read("el('.lift').ariaExpanded"), 'false');
  await click('.lift');
  await until("!!el('.build-message')", 'show the confirmed build');
  await chatLayout();
  assert.deepEqual(
    await read(`Array.from(el('.chat-history').querySelectorAll('.creator-message'), row =>
      [row.querySelector('p').innerText, row.querySelector('.chat-target')?.innerText ?? null])`),
    [
      ['Build a bench', null],
      ['Plant a tree', 'At Baseplate'],
    ],
  );
  assert.deepEqual(await read('requests'), [{ action: 'open' }]);
  await resumeInterview();
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS send states, sidebar tools, Visuals, animation and effect previews, reduced motion, conversation history, Design edits, draft preservation, offline fallback, heading order, top-right actions, long reply, safe text, undo, retry, cancellation, widths, auto-save, pinned build review and interview resume',
  );
} finally {
  await tab.close();
}

import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';
import { confirmBuild, reviewBuild, watchWorkerCard } from './build-plan.mjs';

const tab = await openTab({
  early: [watchWorkerCard, "sessionStorage.setItem('banana.game-brief.v1','A shared park')"],
  env: { WORKER_CARD_TEST: '1', ADDON: '../player' },
});
const { read, send, until, keep } = tab;
try {
  await tab.firstFrame();
  await until('document.querySelector(".tickets")?.hidden===false', 'ticket launcher');
  await tab.playable();
  assert.equal(await read('document.querySelectorAll(".roster button").length'), 0);
  await reviewBuild(tab, 'lights', ['lights']);
  await confirmBuild(tab);
  await until('document.querySelector(".roster .building")', 'manual build');
  await read(`{
  const post=Worker.prototype.postMessage;
  window.batches=[];
  Worker.prototype.postMessage=function(data,...args){
   if(data?.advance&&document.querySelector('#ticket-board')?.open)batches.push(data.advance);
   return post.call(this,data,...args);
  };
  document.querySelector('.tickets').click();
 }`);
  const frame = 'document.querySelector("#ticket-board iframe").contentDocument';
  const live = (selector) => frame + '.querySelector(' + JSON.stringify(selector) + ')';
  await until(live('.live'), 'session build');
  assert.equal(await read('document.title'), 'Banana');
  assert.equal(await read(live('#project') + '.textContent.trim()'), 'Settings');
  await read(live('[data-open^="RUN-"]') + '.click()');
  await until(live('[data-op=test]'), 'build ready for approval', 60000);
  await read(live('[data-op=test]') + '.click()');
  await until(live('form') + '.innerText.includes("All parts verified")', 'parts verified');
  await read(live('[data-op=accept]') + '.click()');
  await until(live('[data-stage="3"] .live'), 'accepted build');
  assert(await read('batches.length>0&&batches.every(n=>n===4)'));
  await read(live('#editor') + '.click()');
  await until('!document.querySelector("#ticket-board")', 'editor restored');
  assert.equal(await read('document.querySelector("[data-do=builds] span").textContent'), '1');

  await send('Page.navigate', { url: tab.origin + '/tickets' });
  await until('document.querySelector("#results article")', 'standalone board');
  assert.equal(await read('document.querySelectorAll(".live").length'), 0);
  assert.equal(await read('document.querySelectorAll("article").length'), 6);
  assert.equal(await read('document.querySelector(".brand").textContent'), 'Banana');
  assert(
    await read(`[...document.querySelectorAll('article')].every(card=>{
    const style=getComputedStyle(card);
    return style.borderWidth==='0px' && style.boxShadow==='none';
  })`),
  );
  assert.equal(await read('document.getAnimations().length'), 0);
  assert.equal(await read('getComputedStyle(document.body).fontSize'), '14px');
  assert.equal(
    await read('getComputedStyle(document.querySelector("article .title")).fontSize'),
    '16px',
  );
  await keep('quests');
  const sound = 'document.querySelector(".sound")';
  await read(sound + '.click()');
  assert.equal(await read(sound + '.getAttribute("aria-pressed")'), 'false');
  await send('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
  });
  for (const view of ['list', 'board']) {
    assert.equal(
      await read(
        `document.querySelector('[data-view=${view}]').click(); document.getAnimations().length`,
      ),
      0,
    );
  }
  await send('Emulation.setEmulatedMedia', { features: [] });
  await read("document.querySelector('#examples').click()");
  assert.equal(await read('document.querySelectorAll("article").length'), 0);
  await read("document.querySelector('#examples').click()");
  await read(`document.querySelector('#new').click();
  document.querySelector('.name').value='Check <bridge> & canal';
  document.querySelector('#form [name=owner]').value='You';
  document.querySelector('#form [name=comment]').value='Review at dusk';
  document.querySelector('#add-step').click();
  document.querySelector('[aria-label=Step]').value='Walk across';
  document.querySelector('.check input').click();
  document.querySelector('#form').requestSubmit()`);
  const ticket = 'document.querySelector(\'[data-id="CV-25"]\')';
  await until(ticket, 'created ticket');
  await send('Page.reload');
  await until(ticket, 'saved ticket');
  assert.equal(await read(sound + '.getAttribute("aria-pressed")'), 'false');
  await read(sound + '.click()');
  assert.equal(
    await read(ticket + '.querySelector(".title").textContent'),
    'Check <bridge> & canal',
  );
  assert.equal(await read(ticket + '.querySelector("bridge")'), null);
  assert.match(await read(ticket + '.innerText'), /1\/1/);
  await read(
    "document.querySelector('#search').value='walk across'; document.querySelector('#search').dispatchEvent(new Event('input'))",
  );
  assert.equal(await read('document.querySelectorAll("article").length'), 1);
  await read(
    "document.querySelector('#reset').click();document.querySelector('#owner').value='Unassigned';document.querySelector('#owner').dispatchEvent(new Event('change'))",
  );
  assert.equal(await read(ticket), null);
  await read("document.querySelector('#reset').click()");
  await read(`{
  const transfer=new DataTransfer();
  const card=${ticket},target=document.querySelector('[data-stage="1"]');
  card.dispatchEvent(new DragEvent('dragstart',{bubbles:true,dataTransfer:transfer}));
  target.dispatchEvent(new DragEvent('drop',{bubbles:true,dataTransfer:transfer}));
 }`);
  assert.equal(await read(ticket + '.closest("section").dataset.stage'), '1');
  await read(ticket + '.querySelector(".more-btn").click()');
  await until('document.querySelector("#actions:popover-open")', 'ticket actions');
  await read(`document.querySelector('[data-move="2"]').click()`);
  await read(ticket + '.querySelector(".title").click()');
  assert.equal(await read('document.querySelector(".comment").innerText'), 'Review at dusk');
  await read('document.querySelector("[value=approve]").click()');
  assert.equal(await read(ticket + '.closest("section").dataset.stage'), '3');

  for (const width of [1280, 1024, 768, 390, 320]) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: 820,
      deviceScaleFactor: 1,
      mobile: false,
    });
    for (const view of ['board', 'list']) {
      await read(`document.querySelector('[data-view=${view}]').click()`);
      assert(
        await read('document.documentElement.scrollWidth<=innerWidth'),
        view + ' layout at ' + width,
      );
      if (width === 390 && view === 'board') await keep('quests-mobile');
    }
  }
  await send('Emulation.clearDeviceMetricsOverride');
  await read(
    `document.querySelector('[data-open="CV-23"]').click();document.querySelector('#start').click()`,
  );
  await until(live('#start'), 'open the selected quest in the editor', 60000);
  assert.equal(await read(live('.name') + '.value'), 'Make a picnic stop');
  assert.equal(await read(live('#start') + '.textContent'), 'Build now');
  await read(live('[name=comment]') + '.value="Near the path";' + live('#start') + '.click()');
  await until('!document.querySelector("#ticket-board")', 'start building');
  await until(
    'document.querySelector(".roster").innerText.includes("Park bench")',
    'editor shows quest',
  );
  const linked = 'document.querySelector("[data-quest=CV-23]")';
  await until(
    linked + '?.innerText.includes("Make a picnic stop")',
    'quest title in active builds',
  );
  assert.match(await read(linked + '.innerText'), /CV-23/);
  await read(linked + '.focus();' + linked + '.click()');
  const task = 'document.querySelector("#planner .task")';
  await until(task + '?.hidden===false', 'inline quest details');
  assert.equal(await read('document.activeElement.dataset.do'), 'close');
  assert.equal(await read('document.querySelector(".roster").offsetHeight'), 0);
  await read('document.activeElement.click()');
  assert(await read('document.activeElement === ' + linked));
  await read(linked + '.click()');
  assert.match(await read(task + '.innerText'), /Add a bench where friends can meet/);
  assert.equal(await read('document.querySelector("#ticket-board")'), null);
  const info = task;
  await until(info + '.querySelector("[data-do=test]")', 'quest ready for review', 60000);
  assert.equal(await read(info + '.querySelector("h2").textContent'), 'Make a picnic stop');
  await read(info + '.querySelector("[data-do=test]").click()');
  await until(info + '.innerText.includes("All parts verified")', 'verified in editor');
  await keep('banana-quest-review');
  await read('document.querySelector(".tickets").click()');
  await until(live('[data-id="CV-23"] .live'), 'linked build');
  assert.equal(await read(`${frame}.querySelectorAll('[data-id="CV-23"]').length`), 1);
  await read(live('[data-open="CV-23"]') + '.click()');
  await until(live('[data-op=test]'), 'quest ready for review', 60000);
  await read(live('[data-op=test]') + '.click()');
  await until(live('form') + '.innerText.includes("All parts verified")', 'quest parts verified');
  await keep('quest-review');
  await read(live('[data-op=accept]') + '.click()');
  await until(live('[data-stage="3"] [data-id="CV-23"]'), 'quest done');
  assert.equal(await read(linked), null, 'accepted ticket leaves active builds');
  assert(await read(task + '.hidden'));
  // Start another card from inside the game and reject it after review.
  await read(live('[data-open="CV-19"]') + '.click();' + live('#start') + '.click()');
  await until('!document.querySelector("#ticket-board")', 'build from inside editor');
  await until('document.querySelector("[data-quest=CV-19] .review")', 'second quest ready', 60000);
  await read('document.querySelector("[data-quest=CV-19]").click()');
  await until(info + '.querySelector("[data-do=test]")', 'second review in editor');
  assert.equal(await read(info + '.querySelector("h2").textContent'), 'Test the park lights');
  await read('document.querySelector(".tickets").click()');
  await until(live('[data-id="CV-19"] .live'), 'second linked build');
  await read(live('[data-open="CV-19"]') + '.click()');
  await until(live('[data-op=remove]'), 'second review', 60000);
  await read(frame + '.defaultView.confirm=()=>true;' + live('[data-op=remove]') + '.click()');
  await until(live('[data-stage="0"] [data-id="CV-19"]'), 'rejected quest returns to Ideas');
  await send('Page.navigate', { url: tab.origin + '/tickets' });
  await until(
    `document.querySelector('[data-stage="3"] [data-id="CV-23"]')`,
    'quest outcome saved',
  );
  assert(await read(`!!document.querySelector('[data-stage="0"] [data-id="CV-19"]')`));
  await read('document.querySelector(\'[data-open="CV-23"]\').click()');
  assert.deepEqual(await read('[...document.querySelectorAll(".comment")].map(p=>p.textContent)'), [
    'Near the path',
  ]);
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS live review, persistence, checklist, search, filters, approval, rejection and responsive layouts',
  );
} finally {
  await tab.close();
}

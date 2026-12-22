import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';

const tab = await openTab({
  early: ["sessionStorage.setItem('banana.game-brief.v1','A shared park')"],
  env: { ADDON: '../player' },
});
const { read, send, until, keep } = tab;
const stray = "document.querySelectorAll('[name=kind], #start, #examples, .live').length";
try {
  await tab.firstFrame();
  await until('document.querySelector(".tickets")?.hidden===false', 'ticket launcher');
  await tab.playable();
  await read(`{
    const post = Worker.prototype.postMessage;
    window.batches = [];
    Worker.prototype.postMessage = function (data, ...args) {
      if (data?.advance && document.querySelector('#ticket-board')?.open) batches.push(data.advance);
      return post.call(this, data, ...args);
    };
    document.querySelector('.tickets').click();
  }`);
  const frame = 'document.querySelector("#ticket-board iframe").contentDocument';
  const embedded = (selector) => frame + '.querySelector(' + JSON.stringify(selector) + ')';
  await until(embedded('section .empty'), 'empty board in the editor');
  assert.equal(await read('document.title'), 'Banana');
  assert.equal(await read(frame + '.querySelectorAll("article").length'), 0);
  assert.equal(await read(embedded('#score') + '.textContent'), '0 of 0 done');
  assert.equal(await read(embedded('#project') + '.offsetHeight'), 0);
  await read(embedded('#new') + '.click()');
  await until(embedded('dialog[open] .name'), 'new task in the editor');
  assert.equal(await read(stray.replace('document', frame)), 0);
  await read(embedded('#close') + '.click()');
  await until('batches.length > 0', 'simulation behind the board');
  assert(await read('batches.every((n) => n === 4)'));
  await read(embedded('#editor') + '.click()');
  await until('!document.querySelector("#ticket-board")', 'editor restored');

  await send('Page.navigate', { url: tab.origin + '/tickets' });
  await until('document.querySelectorAll("section .empty").length===4', 'standalone board');
  assert.equal(await read('document.querySelectorAll("article").length'), 0);
  assert.equal(await read('document.querySelector("#score").textContent'), '0 of 0 done');
  assert(await read('document.querySelector("#project").offsetHeight > 0'));
  assert.equal(await read('document.querySelector(".brand").textContent'), 'Banana');
  assert.equal(await read('document.getAnimations().length'), 0);
  assert.equal(await read('getComputedStyle(document.body).fontSize'), '14px');
  await keep('quests-empty');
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
  await read("document.querySelector('#new').click()");
  assert.equal(await read(stray), 0);
  await read(`document.querySelector('.name').value='Check <bridge> & canal';
  document.querySelector('#form [name=owner]').value='You';
  document.querySelector('#form [name=comment]').value='Review at dusk';
  document.querySelector('#add-step').click();
  document.querySelector('[aria-label=Step]').value='Walk across';
  document.querySelector('.check input').click();
  document.querySelector('#form').requestSubmit()`);
  const ticket = 'document.querySelector(\'[data-id="CV-1"]\')';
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
  assert.equal(await read('document.querySelectorAll("article").length'), 1);
  assert.deepEqual(
    await read(`(() => {
      const card = getComputedStyle(${ticket});
      const title = getComputedStyle(${ticket}.querySelector('.title'));
      return [card.borderWidth, card.boxShadow, title.fontSize];
    })()`),
    ['0px', 'none', '16px'],
  );
  await keep('quests');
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
  assert.equal(await read('document.querySelector("#score").textContent'), '1 of 1 done');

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
  await send('Page.navigate', { url: tab.origin + '/?play' });
  await until('document.querySelector(".tickets")?.hidden===false', 'editor again', 60000);
  await read("document.querySelector('.tickets').click()");
  await until(embedded('[data-stage="3"] [data-id="CV-1"]'), 'same task in the editor');
  assert.equal(await read(frame + '.querySelectorAll("article").length'), 1);
  await read(
    embedded('[data-open="CV-1"]') +
      '.click();' +
      frame +
      '.defaultView.confirm=()=>true;' +
      embedded('#delete') +
      '.click()',
  );
  await until(frame + '.querySelectorAll("section .empty").length===4', 'deleted task');
  assert.deepEqual(tab.complaints, []);
  console.log(
    'PASS empty start, creator tasks, persistence, checklist, search, filters, approval, deletion and responsive layouts',
  );
} finally {
  await tab.close();
}

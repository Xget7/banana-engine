import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const folder = mkdtempSync(join(tmpdir(), 'banana-game-ui-'));
const adapter = join(folder, 'adapter.mjs');
writeFileSync(
  adapter,
  'export const version="banana-control-v1"; export function handle(req, res) { res.writeHead(503).end(); }',
);
let tab;
try {
  tab = await openTab({
    env: {
      ADDON: '../player',
      CITY_CONTROL: adapter,
      WORLD: resolve('baseplate.rbxlx'),
      RELAY_REPLAY: '1',
    },
    early: [
      `
      const nativeFetch=window.fetch;
      window.EventSource=class { addEventListener() {} close() {} };
      window.requests=[];
      window.work={revision:0,reviews:[{job:'coins',label:'Coin counter',approval:'a',path:'ui/coins'}],units:[]};
      window.fetch=async (url,opts)=>{
        if(url!=='/api/turn')return nativeFetch(url,opts);
        const request=JSON.parse(opts.body);
        if(request.action==='live')return Response.json(work);
        requests.push(request);
        if(request.action==='open')return Response.json({live:true});
        if(request.action==='reply')return Response.json({move:'ask',brief:'A race',reply:'Where is the finish line?'});
        if(request.action!=='ui')return Response.json({}, {status:503});
        await new Promise(resolve=>{window.finish=resolve});
        if(request.message==='unclear')return Response.json({kind:'clarify',job:request.id,questions:['Which value does it show?']});
        if(request.message==='offline')return Response.json({}, {status:502});
        work={...work,reviews:[{job:request.id,label:request.message,approval:'a',path:'ui/'+request.id}]};
        return Response.json({kind:'preview',job:request.id});
      };
      window.el=selector=>document.querySelector('#planner '+selector);
      `,
    ],
  });
  const { read, until, send } = tab;
  const click = (selector) => read(`el(${JSON.stringify(selector)}).click()`);
  const draft = async (text) => {
    await read("el('.prompt textarea').select()");
    await send('Input.insertText', { text });
  };
  const draw = async (text) => {
    await draft(text);
    await read('delete window.finish');
    await click('.go');
    await until("typeof window.finish==='function'", 'drawing request');
  };
  const tag = () => read("el('.recipient')?.innerText.trim() ?? null");
  await tab.playable();
  await until("el('.live-work .job b')?.innerText==='Coin counter'", 'screen in the sidebar');
  assert.equal(await read("document.querySelectorAll('#planner aside textarea').length"), 0);
  assert.equal(await tag(), null);

  await draft('A garden race');
  await click('.go');
  await until("el('form').dataset.interview==='question'", 'interview still answers');
  assert.equal(await read('requests.at(-1).action'), 'reply');

  const revise = `Array.from(document.querySelectorAll('#planner .live-work button')).find(button=>button.innerText==='Revise').click()`;
  await read(revise);
  assert.equal(await tag(), 'Editing Coin counter');
  assert.equal(await read("document.activeElement===el('.prompt textarea')"), true);
  await wait(400);
  await tab.keep('game-ui-revise');
  await draw('Make it larger');
  assert.equal(await read("el('.build-message').dataset.state"), 'Building');
  assert.equal(await read("el('.go').disabled"), true);
  assert.deepEqual(await read('requests.at(-1).base'), { job: 'coins', path: 'ui/coins' });
  await read('finish()');
  await until("!el('.recipient')", 'revision sent');
  assert.equal(await read("el('.build-message').dataset.state"), 'Ready');

  await read(revise);
  await draw('unclear');
  await read('finish()');
  await until("el('.idea-heading')?.innerText==='Which value does it show?'", 'question');
  assert.equal(await read("el('.prompt textarea').value"), 'unclear');
  assert.equal(await tag(), 'Editing Make it larger');
  await draw('offline');
  await read('finish()');
  await until("el('#worker-list > [role=alert]')?.textContent==='Workflow unavailable'", 'failure');
  assert.equal(await read("el('.prompt textarea').value"), 'offline');
  await click('.recipient');
  assert.equal(await read("el('.idea-copy [role=alert]')"), null);
  assert.equal(await read("el('.idea-heading').innerText"), 'Where is the finish line?');

  for (const width of [1280, 390, 320]) {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: 650,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await wait(200);
    await read(revise);
    await wait(200);
    assert(
      await read(`{
        const form=el('form'), box=form.getBoundingClientRect(), chip=el('.recipient').getBoundingClientRect();
        const grip=el('.chat-grip').getBoundingClientRect();
        box.left>=0 && box.right<=innerWidth && form.scrollWidth<=form.clientWidth && chip.right<=grip.left
      }`),
      'revision fits at ' + width,
    );
    await click('.recipient');
  }
  assert.deepEqual(
    tab.complaints.filter((text) => !text.includes('502')),
    [],
  );
  console.log('PASS one prompt, revision, question, failure and widths');
} finally {
  await tab?.close();
  rmSync(folder, { recursive: true, force: true });
}

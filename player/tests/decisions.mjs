import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { openTab } from '../../web/tab.mjs';
import { key as ticketKey } from '../quests/config.js';
import { watchWorkerCard } from './build-plan.mjs';

const idea =
  'Players play solo. They start with zero coins, sell each carrot for five coins and spend twenty coins on their first sprinkler.';
const saved = "sessionStorage.getItem('banana.game-brief.v1')";
const draft = 'Add a windmill';

async function exercise(width, height, sketch) {
  const tab = await openTab({
    env: {
      ADDON: '../player',
      CITY_CONTROL: '',
      WORKER_CARD_TEST: '1',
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
        if(!${sketch}){
          const response=await nativeFetch(url,opts);
          window.openStatus=response.status;
          return response;
        }
        if(request.action==='open')return Response.json({live:true});
        if(request.action==='reply'&&!request.previous)
          return Response.json({move:'sketch',brief:request.message,reply:''});
        return Response.json({}, {status:422});
      };
      window.board=()=>document.querySelector('#design-board:modal');
      window.chat=()=>document.querySelector('#planner form .prompt :is(textarea,input):not([hidden])');
      window.point=label=>{
        const root=board()||document.querySelector('#planner');
        const target=Array.from(root.querySelectorAll('textarea,input,button'))
          .find(b=>b.offsetWidth && !b.disabled && (b.ariaLabel===label||(b.querySelector('strong')||b).innerText.trim()===label));
        if(!target)return null;
        const box=target.getBoundingClientRect();
        const x=box.x+box.width/2, y=box.y+box.height/2;
        return target.contains(document.elementFromPoint(x,y)) && {x,y};
      };
      `,
    ],
  });
  const { read, send, until } = tab;
  async function keep(stage) {
    await until(
      "document.getAnimations().every(a=>a.playState!=='running'||a.effect.getComputedTiming().endTime===Infinity)",
      `${stage} transitions complete`,
      3000,
    );
    await tab.keep(`ba96-design-${width}-${stage}`);
  }
  async function point(label) {
    const expression = `point(${JSON.stringify(label)})`;
    await until(expression, `${label} is reachable`, 5000);
    return read(expression);
  }
  async function click(label) {
    const position = await point(label);
    for (const type of ['mousePressed', 'mouseReleased'])
      await send('Input.dispatchMouseEvent', { type, ...position, button: 'left', clickCount: 1 });
  }
  async function openDesign() {
    await until(
      `${saved}===${JSON.stringify(idea)} && chat()?.offsetWidth && !chat().readOnly`,
      'settled idea',
    );
    assert.equal(
      await read("document.querySelector('#planner form :is(.decisions,.design-link)')"),
      null,
    );
    await keep('ready');
    await click(await read('chat().ariaLabel'));
    await send('Input.insertText', { text: draft });
    assert.equal(await read('chat().value'), draft);
    await keep('chat');
    if (width === 320) await click('Toggle planner');
    await point('Design');
    await keep('sidebar');
    await click('Design');
  }
  async function layout() {
    await until(
      `{
      const dialog=board(), list=dialog?.querySelector('.decisions');
      const box=dialog?.getBoundingClientRect();
      list?.clientHeight>0 && list.scrollWidth<=list.clientWidth &&
        dialog.scrollWidth<=dialog.clientWidth && box.left>=0 && box.top>=0 &&
        box.right<=innerWidth && box.bottom<=innerHeight
    }`,
      'Design fits the viewport',
      5000,
    );
  }
  async function plan(stage, applied = false) {
    await layout();
    await point('Rewards');
    assert.equal(await read("!!board().querySelector('.idea-undo')?.offsetWidth"), applied);
    assert.equal(await read('chat().value'), draft);
    assert.equal(await read(saved), applied ? idea.replace('five', 'four') : idea);
    assert.deepEqual(
      await read(`Array.from(board().querySelector('.decisions').children, row=>
        [row.querySelector('strong').innerText,row.querySelector('span').innerText])`),
      [
        ['Players', 'Players play solo.'],
        ['Starting balance', 'They start with zero coins'],
        ['Rewards', `sell each carrot for ${applied ? 'four' : 'five'} coins`],
        ['First purchase', 'spend twenty coins on their first sprinkler.'],
        ['Progression', `${applied ? 5 : 4} sales to first purchase`],
      ],
    );
    if (
      await read(
        "board().querySelector('.decisions').scrollHeight>board().querySelector('.decisions').clientHeight",
      )
    ) {
      await send('Input.dispatchMouseEvent', {
        type: 'mouseWheel',
        ...(await point('Rewards')),
        deltaX: 0,
        deltaY: 300,
      });
      await until(
        `{
        const list=board().querySelector('.decisions');
        list.scrollTop+list.clientHeight>=list.scrollHeight-1
      }`,
        'progression is reachable by scrolling',
        3000,
      );
    }
    await keep(stage);
  }
  async function selectRewards() {
    await click('Rewards');
    await until(
      `{
      const field=board()?.querySelector('.design-editor textarea');
      field===document.activeElement && field.value==='sell each carrot for five coins' &&
        field.selectionStart===0 && field.selectionEnd===field.value.length
    }`,
      'Rewards is selected for editing',
      3000,
    );
    assert.equal(await read("board().querySelectorAll('textarea').length"), 1);
    assert.equal(await read("board().querySelectorAll('.decisions > button:enabled').length"), 0);
    assert.equal(await read("board().querySelector('.design-save').disabled"), true);
  }
  async function preview() {
    await selectRewards();
    await send('Input.insertText', { text: 'Make that four coins' });
    await layout();
    await point('Save');
    await point('Cancel');
    assert.equal(await read("board().querySelector('.design-task')"), null);
    assert.deepEqual(
      await read(
        `Array.from(board().querySelectorAll('.design-preview :is(del,ins),.design-effect :is(strong,del,ins)'), node=>node.innerText)`,
      ),
      [
        'sell each carrot for five coins',
        'sell each carrot for four coins',
        'Progression',
        '4 sales',
        '5 sales',
      ],
    );
    assert.equal(await read('chat().value'), draft);
    assert.equal(await read(saved), idea);
  }
  async function newTask() {
    const store = `localStorage.getItem(${JSON.stringify(ticketKey)})`;
    assert.equal(await read(store), null);
    await selectRewards();
    await keep('selected');
    await click('New task');
    const frame = "document.querySelector('#ticket-board iframe')?.contentDocument";
    await until(`${frame}?.querySelector('dialog[open] input.name')`, 'unsaved task draft', 5000);
    assert.equal(await read(`${frame}.querySelector('#ticket-id').innerText`), 'New task');
    assert.equal(
      await read(`${frame}.querySelector('input.name').value`),
      'sell each carrot for five coins',
    );
    assert.equal(await read(`${frame}.querySelector('[name=description]').value`), '');
    assert.equal(await read(`${frame}.querySelector('[name=kind]').value`), '');
    assert.equal(await read(`${frame}.querySelector('#save').innerText`), 'Add task');
    assert.equal(await read(store), null);
    assert.equal(await read(saved), idea);
    assert.equal(await read('chat().value'), draft);
    await keep('task');
  }
  try {
    await tab.playable();
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await click('Game idea');
    await send('Input.insertText', { text: idea });
    await click('Send idea');
    await openDesign();
    await plan('idea');
    await preview();
    await keep('review');
    await click('Cancel');
    await plan('cancel');
    await preview();
    await click('Save');
    await plan('saved', true);
    await click('Undo');
    await plan('undo');
    await newTask();
    const requests = [{ action: 'open' }];
    if (sketch) requests.push({ action: 'reply', previous: null, message: idea });
    assert.deepEqual(await read('requests'), requests);
    assert.deepEqual(await read('[window.proposed,buildCommands,workerJobs]'), [null, [], {}]);
    if (!sketch) assert.equal(await read('openStatus'), 503);
    assert.deepEqual(
      tab.complaints.filter(
        (line) => sketch || !line.includes('503') || !line.endsWith(`${tab.origin}/api/turn`),
      ),
      [],
    );
    console.log(
      'PASS Design preview, cancel, save, undo, unsaved To-do and preserved chat draft at',
      width,
    );
  } finally {
    await tab.close();
  }
}

await exercise(1280, 900, true);
await exercise(320, 568, false);

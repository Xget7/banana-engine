import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { openTab } from '../../web/tab.mjs';
import { watchWorkerCard } from './build-plan.mjs';

const idea =
  'Players play solo. They start with zero coins, sell each carrot for five coins and spend twenty coins on their first sprinkler.';
const saved = "sessionStorage.getItem('banana.game-brief.v1')";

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
      window.el=selector=>document.querySelector('#planner form '+selector);
      window.point=label=>{
        const target=Array.from(document.querySelectorAll('#planner form :is(textarea,button)'))
          .find(b=>b.ariaLabel===label||(b.querySelector('strong')||b).innerText===label);
        if(!target||target.disabled)return null;
        const box=target.getBoundingClientRect();
        const x=box.x+box.width/2, y=box.y+box.height/2;
        return target.contains(document.elementFromPoint(x,y)) && {x,y};
      };
      `,
    ],
  });
  const { read, send, until } = tab;
  const keep = (stage) => tab.keep(`ba96-${width}-${stage}`);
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
  async function enter(label, text, submit) {
    await click(label);
    await send('Input.insertText', { text });
    await click(submit);
  }
  async function layout(title) {
    await until(
      `{
      const heading=el('.idea-heading'), list=el('.decisions');
      const form=document.querySelector('#planner form').getBoundingClientRect();
      heading?.innerText===${JSON.stringify(title)} && list?.clientHeight>0 &&
        heading.getBoundingClientRect().bottom<=list.getBoundingClientRect().top &&
        list.scrollWidth<=list.clientWidth &&
        form.left>=0 && form.top>=0 && form.right<=innerWidth && form.bottom<=innerHeight
    }`,
      `${title} fits above the decisions`,
      5000,
    );
  }
  async function plan(stage, applied = false) {
    await layout('Your game');
    assert.equal(await read(saved), applied ? idea.replace('five', 'four') : idea);
    assert.deepEqual(
      await read(`Array.from(el('.decisions').children, row=>
        [row.querySelector('strong').innerText,row.querySelector('span').innerText])`),
      [
        ['Players', 'Players play solo.'],
        ['Starting balance', 'They start with zero coins'],
        ['Rewards', `sell each carrot for ${applied ? 'four' : 'five'} coins`],
        ['First purchase', 'spend twenty coins on their first sprinkler.'],
        ['Progression', `${applied ? 5 : 4} sales to first purchase`],
      ],
    );
    if (await read("el('.decisions').scrollHeight>el('.decisions').clientHeight")) {
      await send('Input.dispatchMouseEvent', {
        type: 'mouseWheel',
        ...(await point('Rewards')),
        deltaX: 0,
        deltaY: 300,
      });
      await until(
        `{
        const list=el('.decisions');
        list.scrollTop+list.clientHeight>=list.scrollHeight-1
      }`,
        'progression is reachable by scrolling',
        3000,
      );
    }
    await keep(stage);
  }
  async function preview() {
    await click('Rewards');
    await enter('Change Rewards', 'Make that four coins', 'Review changes');
    await layout('Review changes');
    assert.deepEqual(
      await read(`Array.from(el('.decisions').children, row=>
        Array.from(row.querySelectorAll('strong, del, ins'),node=>node.innerText))`),
      [
        ['Rewards', 'sell each carrot for five coins', 'sell each carrot for four coins'],
        ['Progression', '4 sales', '5 sales'],
      ],
    );
    assert.equal(await read(saved), idea);
    assert.equal(await read("el('.build-tools')"), null);
  }
  try {
    await tab.playable();
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await enter('Your game idea', idea, 'Send idea');
    await plan('idea');
    await preview();
    await keep('review');
    await click('Discard');
    await plan('discard');
    await preview();
    await click('Apply changes');
    await plan('applied', true);
    await click('Undo');
    await plan('undo');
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
    console.log('PASS section preview, discard, apply and undo without building at', width);
  } finally {
    await tab.close();
  }
}

await exercise(1280, 900, true);
await exercise(320, 568, false);

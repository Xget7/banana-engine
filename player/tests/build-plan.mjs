import assert from 'node:assert/strict';

export const watchWorkerCard = `(() => {
  const post=Worker.prototype.postMessage;
  const cardPrefix='client Output CITY_CARD ', jobPrefix='server Output CITY_PLAN ';
  window.workerCard={};
  window.workerJobs={};
  window.buildCommands=[];
  let listening=false;
  Worker.prototype.postMessage=function(data,...args) {
    if (data?.advance && !listening) {
      listening=true;
      this.addEventListener('message',({data})=>{
        for (const line of data.logs || []) {
          if (line.startsWith(cardPrefix)) window.workerCard=JSON.parse(line.slice(cardPrefix.length));
          if (!line.startsWith(jobPrefix)) continue;
          const job=JSON.parse(line.slice(jobPrefix.length));
          if (job.proposal) window.workerProposal=job;
          if (job.id) workerJobs[job.id]=job;
        }
      });
    }
    const fire=data?.fire;
    if (fire?.event==='CityPlanner') {
      if (fire.args[0]==='propose') window.proposed=fire.args;
      if (['build','buildAtPins'].includes(fire.args[0])) buildCommands.push(fire.args);
    }
    return post.call(this,data,...args);
  };
})()`;

export async function inspectWorkerCard({ read, until }) {
  await until(
    `{
      const [x,y,w,h]=workerCard.rect||[], form=document.querySelector('#planner form').getBoundingClientRect();
      const canvas=document.querySelector('canvas'), view=canvas.getBoundingClientRect();
      const left=view.left+x, top=view.top+y;
      w>0 && h>0 && x>=0 && y>=0 && x+w<=view.width && y+h<=view.height &&
        (top+h<=form.top || top>=form.bottom || left+w<=form.left || left>=form.right) &&
        document.elementFromPoint(left+12,top+15)===canvas &&
        Object.keys(workerCard.buttons).length && Object.values(workerCard.buttons).every(([bx,by])=>bx>x && by>y && bx<x+w && by<y+h &&
          document.elementFromPoint(view.left+bx,view.top+by)===canvas)
    }`,
    'the worker title and controls are reachable on the canvas outside the composer',
    5000,
  );
  await until(
    `{
      const [left,top,right,bottom]=workerCard.helmetBounds||[];
      const view=document.querySelector('canvas').getBoundingClientRect();
      left>=0 && top>=0 && right>left && bottom>top && right<=view.width && bottom<=view.height
    }`,
    'the selected worker’s entire helmet projects inside the game viewport',
    5000,
  );
  assert.equal(await read("document.querySelector('.build-plan, .worker-review')"), null);
  const card = await read('workerCard');
  const anchor = await read(
    'workerCard.id ? workerJobs[workerCard.id].anchor : workerProposal.anchors[workerCard.slot-1]',
  );
  assert.equal(card.worker, `Builder${card.turn}_${card.slot}`);
  assert.equal(anchor.length, 3);
  assert(
    Math.hypot(...anchor.map((v, i) => v - card.adornee[i])) < 0.5,
    'the native card is attached to the selected worker’s helmet',
  );
  return card;
}

export async function inspectShots({ read, until }) {
  await until(
    'workerCard.loaded===4 && workerCard.buttons?.Shot4',
    'four loaded build thumbnails',
    8000,
  );
  const { shots, cost } = await read('workerCard');
  assert.equal(cost, 'Est. 0 credits');
  assert(shots.Shot1.image);
  for (let i = 1; i <= 4; i++) {
    const shot = shots['Shot' + i];
    assert.equal(shot.image, shots.Shot1.image);
    assert.deepEqual(shot.rect, [(i - 1) * 192, 0, 192, 120]);
    assert(shot.width > 0 && shot.height > 0);
  }
  return shots;
}

async function inspectPlan(tab, kind, slot, pinned) {
  await tab.until(
    `workerCard.kind===${JSON.stringify(kind)} && workerCard.slot===${slot} &&
      workerCard.turn===window.workerProposal?.proposal && workerCard.id===0`,
    `the ${kind} worker presents its own plan`,
    10000,
  );
  const card = await inspectWorkerCard(tab);
  assert.equal(card.point, pinned ? slot : 0);
  assert(card.title.toLowerCase().includes(kind));
  assert(card.steps.length > 1 && card.steps.every((step) => step.trim()));
  assert(card.outcome.trim());
  assert(card.textSize >= 12 && card.textSize < card.titleSize && card.titleSize <= 18);
  return inspectShots(tab);
}

async function pressPoint(send, [x, y]) {
  for (const type of ['mousePressed', 'mouseReleased'])
    await send('Input.dispatchMouseEvent', { type, button: 'left', clickCount: 1, x, y });
}

export async function pressWorkerAction({ read, send, until }, action) {
  const point = `{
    const [x,y]=workerCard.buttons?.[${JSON.stringify(action)}]||[];
    const canvas=document.querySelector('canvas'), view=canvas.getBoundingClientRect();
    const page=[view.left+x,view.top+y];
    Number.isFinite(x) && Number.isFinite(y) && document.elementFromPoint(...page)===canvas && page
  }`;
  await until(point, `${action} is reachable on the canvas`, 5000);
  await pressPoint(send, await read(point));
}

async function nextPlan(tab) {
  const before = await tab.read('buildCommands.length');
  await pressWorkerAction(tab, 'next-plan');
  await tab.until(
    "workerCard.slot===2 && workerCard.buttons?.['confirm-build']",
    'next plan',
    3000,
  );
  assert.equal(
    await tab.read('buildCommands.length'),
    before,
    'Next plan must not approve either build',
  );
  assert.equal(await tab.read("document.querySelector('.roster .building')"), null);
}

export async function reviewBuild(tab, command, kinds, pinned = false) {
  const { read, send, until } = tab;
  const before = await read('buildCommands.length');
  await read("document.querySelector('#planner form input').select()");
  await send('Input.insertText', { text: command });
  await until("!document.querySelector('#planner .go').disabled", 'enabled send button');
  await pressPoint(
    send,
    await read(`{
    const go=document.querySelector('#planner .go').getBoundingClientRect();
    [go.x+go.width/2,go.y+go.height/2]
  }`),
  );
  const first = await inspectPlan(tab, kinds[0], 1, pinned);
  assert.equal(await read("document.querySelector('#planner form input').value"), '');
  if (kinds.length === 2) {
    assert.equal(await read("workerCard.buttons['confirm-build']"), undefined);
    await nextPlan(tab);
    const second = await inspectPlan(tab, kinds[1], 2, pinned);
    if (kinds[0] !== kinds[1]) assert.notEqual(first.Shot1.image, second.Shot1.image);
    await pressWorkerAction(tab, 'back-plan');
    await inspectPlan(tab, kinds[0], 1, pinned);
    assert.equal(await read("workerCard.buttons['confirm-build']"), undefined);
  }
  assert.equal(await read('buildCommands.length'), before);
  assert.equal(await read("document.querySelector('#planner .roster button')"), null);
}

export async function confirmBuild(tab) {
  if (await tab.read("workerCard.buttons['next-plan']")) {
    await nextPlan(tab);
    await inspectWorkerCard(tab);
  }
  await pressWorkerAction(tab, 'confirm-build');
  await tab.until('!workerCard.rect', 'plan closed after approval', 3000);
}

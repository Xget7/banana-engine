import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';

const folder = mkdtempSync(join(tmpdir(), 'banana-test-world-'));
const source = (name, text) =>
  `<Item class="Script" referent="${name}"><Properties><string name="Name">${name}</string><ProtectedString name="Source">${text}</ProtectedString></Properties></Item>`;
const work = `<roblox version="4"><Item class="Part" referent="part"><Properties><string name="Name">TestPart</string><bool name="Anchored">true</bool><CoordinateFrame name="CFrame"><X>0</X><Y>6</Y><Z>-24</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame><Vector3 name="size"><X>12</X><Y>8</Y><Z>2</Z></Vector3></Properties></Item>${source(
  'TestScript',
  'local made=Instance.new("Folder") made.Name="TestEffect" made.Parent=workspace print("TEST SCRIPT RAN")',
)}</roblox>`;
const adapter = join(folder, 'adapter.mjs');
writeFileSync(
  adapter,
  `export const version='banana-control-v1';
export function handle(req, res) { res.writeHead(503).end(); }
export async function testWorld(req, job) {
  if (!req.headers.host) throw Error('no request');
  if (job === 'broken') throw Error('PRIVATE ADAPTER DETAIL');
  if (job === 'plan' || job === 'other') return { model: ${JSON.stringify(work)} };
}`,
);

const host = `
  const nativeFetch=window.fetch;
  window.EventSource=class { addEventListener() {} close() {} };
  window.fetch=async (url,options)=>{
    if(url!=='/api/turn')return nativeFetch(url,options);
    if(JSON.parse(options.body).action==='status')return Response.json({jobs:[]});
    return Response.json({},{status:503});
  };
  window.states=[];
  window.lines=[];
  window.keys=[];
  document.addEventListener('banana-test-state',({detail})=>states.push(detail.job+' '+detail.state));
  const post=Worker.prototype.postMessage;
  Worker.prototype.postMessage=function(data,...rest){
    if(data?.key)keys.push(data.key);
    if(data?.advance&&!window.scene){
      window.scene=this;
      this.addEventListener('message',({data})=>lines.push(...(data.logs||[])));
    }
    return post.call(this,data,...rest);
  };
`;

const shots = process.env.SHOTS;
if (shots) mkdirSync(shots, { recursive: true });
let tab;
try {
  tab = await openTab({
    env: {
      ADDON: '../player',
      CITY_CONTROL: adapter,
      WORLD: resolve('baseplate.rbxlx'),
      RELAY_REPLAY: '1',
    },
    early: [host],
    focused: true,
  });
  const { read, until, send } = tab;
  const picture = async (name) => {
    if (!shots) return;
    const { data } = await send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(join(shots, name + '.png'), Buffer.from(data, 'base64'));
  };
  const inside = "document.querySelector('#test-world iframe')?.contentWindow";
  let asked = 0;
  const ask = async (page, server, script) => {
    const tag = 'ASK' + ++asked;
    await read(
      `void ${page}.scene.postMessage(${JSON.stringify({ server, script: `print("${tag}="..tostring((function() ${script} end)()))` })})`,
    );
    return async () => {
      const found = `${page}.lines.find(line=>line.includes(${JSON.stringify(tag + '=')}))`;
      await until('!!' + found, script.slice(0, 60), 8000);
      return (await read(found)).split(tag + '=')[1];
    };
  };
  const run = async (page, server, script) => (await ask(page, server, script))();
  const look = `local names={} for _,o in game:GetDescendants() do
    if o.Name=="TestPart" or o.Name=="TestScript" or o.Name=="TestEffect" then table.insert(names,o.Name) end end
    table.sort(names) return table.concat(names,",")`;
  const absent = async (when) => {
    assert.equal(await run('window', true, look), '', when + ', server');
    assert.equal(await run('window', false, look), '', when + ', client');
    assert(!(await read("lines.some(line=>line.includes('TEST SCRIPT RAN'))")), when);
  };
  const workers = async () =>
    (await send('Target.getTargets', { filter: [{ type: 'worker' }] })).targetInfos.length;
  const alone = async (what) => {
    for (const end = Date.now() + 90000; (await workers()) !== 1; await wait(200))
      assert(Date.now() < end, what);
  };
  const open = (job) =>
    read(
      `void document.dispatchEvent(new CustomEvent('banana-test',{detail:{job:${JSON.stringify(job)}}}))`,
    );
  const heard = (job, state) =>
    until(`states.at(-1)===${JSON.stringify(job + ' ' + state)}`, job + ' ' + state, 90000);
  const press = async (code, key, virtual) => {
    for (const type of ['keyDown', 'keyUp'])
      await send('Input.dispatchKeyEvent', {
        type,
        code,
        key,
        windowsVirtualKeyCode: virtual,
      });
  };
  const frames = () => read("document.querySelectorAll('#test-world iframe').length");
  const step = () => read('rookLoad.step');

  await tab.playable();
  await wait(500);
  await absent('before');
  await alone('the decoders of the creator leave');
  await open('plan');
  await heard('plan', 'playing');
  assert.deepEqual(await read('states'), ['plan loading', 'plan playing']);
  assert((await workers()) > 1, 'the copy has its own workers');
  await wait(1500);
  assert.equal(await run(inside, true, look), 'TestEffect,TestPart,TestScript');
  assert(await read(`${inside}.lines.some(line=>line.includes('TEST SCRIPT RAN'))`));
  assert.equal(
    await read(
      `[...${inside}.document.querySelectorAll('#interview,#planner,#models,#items,.omnibox,#sync:not([hidden])')].length`,
    ),
    0,
    'the copy is bare',
  );
  await picture('test-playing');

  const during = await ask('window', true, look);
  const frozen = await step();
  await wait(500);
  assert.equal(await step(), frozen, 'the world of the creator is paused');
  await read('keys.length=0');
  await press('KeyW', 'w', 87);
  await until(`${inside}.keys.includes('KeyW')`, 'the copy gets the key', 3000);
  assert.deepEqual(await read('keys'), [], 'the world of the creator gets no key');

  await press('Escape', 'Escape', 27);
  await heard('plan', 'closed');
  assert.equal(await frames(), 0);
  await alone('closing ends the workers of the copy');
  await until(`rookLoad.step>${frozen + 30}`, 'the world of the creator resumes', 8000);
  assert.equal(await during(), '', 'during');
  await absent('after');
  await read("fetch('world').then(answer=>answer.text()).then(text=>{window.saved=text})");
  await until('!!window.saved', 'the exported place');
  assert.equal(await read("saved.includes('<roblox')&&!saved.includes('TestPart')"), true);

  await open('plan');
  await heard('plan', 'playing');
  await open('plan');
  await open('other');
  await heard('other', 'playing');
  assert.equal(await frames(), 1, 'only one copy at a time');
  assert(await read("states.includes('plan closed')"));
  await read("document.querySelector('#test-world button').focus(); keys.length=0");
  await press('KeyW', 'w', 87);
  await wait(300);
  assert.deepEqual(await read(`[keys, ${inside}.keys]`), [[], []]);
  await read("document.querySelector('#test-world button').click()");
  await heard('other', 'closed');
  assert.equal(await frames(), 0);

  for (const job of ['gone', 'broken']) {
    await open(job);
    await heard(job, 'failed');
    await picture('test-failed');
    await read("document.querySelector('#test-world button').click()");
    await heard(job, 'closed');
  }
  assert(!tab.heard.join('\n').includes('PRIVATE ADAPTER DETAIL'));

  const waiting = (jobs) =>
    read(
      `void document.dispatchEvent(new CustomEvent('banana-work',{detail:${JSON.stringify({ drafts: [], units: [], reviews: jobs.map((job) => ({ job, label: 'Plan', approval: 'digest', center: [0, 0, 0] })) })}}))`,
    );
  await waiting(['plan']);
  await open('plan');
  await waiting(['plan']);
  await heard('plan', 'playing');
  assert.equal(await frames(), 1);
  await waiting([]);
  await heard('plan', 'closed');
  assert.equal(await frames(), 0);
  await alone('the copy of finished work leaves no worker');
  await absent('at the end');

  console.log('PASS test world');
} finally {
  if (tab) {
    console.log(await tab.read('JSON.stringify(states)'), tab.complaints.slice(-3));
    await tab.close();
  }
  rmSync(folder, { recursive: true, force: true });
}

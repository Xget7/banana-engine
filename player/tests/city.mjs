// Run the shared player with a disposable test add-on. Only the editor's
// source files are linked into it. No runtime copies or source rewriting.
import assert from 'node:assert/strict';
import {
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';

const mode = process.argv[2];
assert(['life', 'items', 'models'].includes(mode));
const dir = mkdtempSync(join(tmpdir(), 'city-check-'));
let tab;
try {
  const root = new URL('../', import.meta.url);
  for (const name of readdirSync(root)) {
    if (/\.(luau|css|js|html|svg|png)$/.test(name))
      symlinkSync(new URL(name, root), join(dir, name));
  }
  symlinkSync(new URL('quests', root), join(dir, 'quests'));
  symlinkSync(new URL('test-addon.mjs', import.meta.url), join(dir, 'addon.mjs'));
  writeFileSync(
    join(dir, 'driver.js'),
    `
 export function attach({worker,fire}){
  window.lines=[];
  window.command=(script,server)=>worker.postMessage({script,server});
  window.fire=fire;
  const start=AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start=function(...args){
   this.onended=()=>lines.push('oof ended '+this.context.state);
   return start.apply(this,args);
  };
  return {read(logs){lines.push(...logs.filter(line=>/CITY_(ITEM|MODEL)|MODEL_TEST|BARE /.test(line)))}};
 }`,
  );
  tab = await openTab({ env: { ADDON: dir, WORLD: world } });
  const { send, read, until } = tab;
  await tab.playable();
  const seen = (text, count = 1) =>
    until(
      'lines.filter(line=>line.includes(' + JSON.stringify(text) + ')).length>=' + count,
      text,
      30000,
    );
  const command = (source, server = true) =>
    read('command(' + JSON.stringify(source) + ',' + server + ')');
  const key = async (code, key, windowsVirtualKeyCode) => {
    for (const type of ['keyDown', 'keyUp'])
      await send('Input.dispatchKeyEvent', { type, code, key, windowsVirtualKeyCode });
  };
  const die = () => command('game.Players:GetPlayers()[1].Character.Humanoid.Health=0');
  if (mode === 'life') {
    await key('KeyC', 'c', 67);
    await seen('BARE CITY_READY');
    await die();
    await seen('BARE CITY_READY', 2);
    await wait(900);
    await command(
      'local root=game.Players.LocalPlayer.Character.HumanoidRootPart; print("BARE second",root.Position); root.CFrame=CFrame.new(0,workspace.FallenPartsDestroyHeight+5,0)',
      false,
    );
    await seen('BARE CITY_READY', 3);
    await wait(900);
    await command(
      'print("BARE third",game.Players.LocalPlayer.Character.HumanoidRootPart.Position)',
      false,
    );
    await seen('BARE third');
    await seen('oof ended running', 2);
    const logs = await read('lines');
    for (const end of ['CITY_DIED', 'oof ended running'])
      assert.equal(logs.filter((s) => s.endsWith(end)).length, 2);
    const spawns = logs.filter((s) => /BARE (CITY_READY|second|third) /.test(s));
    assert.equal(spawns.length, 5);
    for (const line of spawns) {
      const [x, y, z] = line
        .split(/BARE \w+ /)[1]
        .split(',')
        .map(Number);
      assert(Math.abs(x - 320) < 5 && Math.abs(z - 2500) < 5 && y > 423 && y < 430, line);
    }
    await tab.keep('respawn');
  } else if (mode === 'items') {
    await seen('slot 1 Lantern');
    await wait(750);
    const box = await read("document.querySelector('canvas').getBoundingClientRect().toJSON()");
    const x = box.left + box.width / 2;
    const y = box.bottom - 63;
    const use = async () => {
      await wait(250);
      for (const type of ['mousePressed', 'mouseReleased']) {
        await send('Input.dispatchMouseEvent', {
          type,
          x,
          y: box.top + box.height / 2,
          button: 'left',
          clickCount: 1,
        });
        await wait(120);
      }
    };
    assert(
      await read(`document.querySelector('#planner form').getBoundingClientRect().bottom > ${y}`),
    );
    for (const type of ['mousePressed', 'mouseReleased']) {
      await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
      await wait(120);
    }
    await seen('held 1');
    await use();
    await seen('note Lantern on');
    assert(!(await read('lines.some(s=>s.includes("slot 2 Beacon"))')), 'Beacon claimed early');
    await key('KeyE', 'e', 69);
    await seen('slot 2 Beacon');
    await until(
      `[-32,32].every(dx=>document.elementFromPoint(${x}+dx,${y})===document.querySelector('canvas')) &&
        !!document.elementFromPoint(${x},${y})?.closest('#planner form')`,
      'two foreground slots with a clickable gap between them',
    );
    await use();
    await seen('note Beacon on');
    await key('Digit2', '2', 50);
    await seen('clear 2');
    await read("fire('CityItems','load',123456789012345)");
    await seen('slot 3 Pearl');
    for (let n = 1; n <= 2; n++) {
      await wait(750);
      await key('Digit3', '3', 51);
      await seen('held 3', n);
      await use();
      await seen('note Pearl on', n);
      if (n === 1) {
        await die();
        await seen('CITY_ITEM hide');
        await seen('CITY_ITEM show', 2);
        await seen('BARE CITY_READY', 2);
      }
    }
    assert(!(await read('lines.some(line=>line.includes("unexpected"))')));
    await tab.keep('items');
  } else {
    const panel = 'document.querySelector("#models")';
    await read(panel + '.open=true');
    const binary = join(
      homedir(),
      'Library/Application Support/Rook/content/packages/models/Thumbnails/Mannequins/R6.rbxm',
    );
    const rows = [];
    for (const file of [new URL('model-test.rbxmx', import.meta.url), null, binary]) {
      if (file) {
        const name = file === binary ? 'R6.rbxm' : 'model-test.rbxmx';
        const bytes = readFileSync(file).toString('base64');
        await read(`{
     const transfer=new DataTransfer();
     transfer.items.add(new File([Uint8Array.fromBase64('${bytes}')],'${name}'));
     const input=${panel}.querySelector('[type=file]');
     input.files=transfer.files;input.dispatchEvent(new Event('change'));
    }`);
      } else
        await read(
          `${panel}.querySelector('form input').value='https://create.roblox.com/store/asset/45678901/Test';${panel}.querySelector('form').requestSubmit()`,
        );
      await until('!' + panel + '.querySelector("fieldset").hidden', 'inspection');
      if (!file)
        await read(`window.confirm=()=>true;${panel}.querySelector('[name=active]').checked=true`);
      await read(panel + '.querySelector("fieldset button").click()');
      const row = panel + '.querySelector(".imports span").textContent';
      await until(row + '.includes(" instances")', 'insert');
      rows.push(await read(row));
    }
    await read(panel + '.querySelector(".imports > div:last-child button").click()');
    await seen('CITY_ITEM remove 9');
    await seen('removed');
    const logs = await read('lines');
    assert.equal(logs.filter((l) => l.includes('MODEL_TEST ran')).length, 1);
    assert(logs.some((l) => l.includes('MODEL_TEST ran true 42')));
    assert(logs.some((l) => l.includes('CITY_ITEM slot 9 Marker')));
    assert(logs.some((l) => l.includes('ready 37 instances')));
    assert.match(rows[2], /R6[.]rbxm +37 instances/);
  }
  assert.deepEqual(tab.complaints, []);
  console.log('PASS', mode);
} catch (error) {
  if (tab)
    console.error(
      await tab.read('[window.lines?.slice(-20),document.querySelector("#models")?.innerText]'),
      tab.complaints.slice(-3),
    );
  throw error;
} finally {
  await tab?.close();
  rmSync(dir, { recursive: true, force: true });
}

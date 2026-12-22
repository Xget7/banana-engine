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
import { join, resolve } from 'node:path';
import { openTab, wait } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';

const mode = process.argv[2];
assert(['life', 'items', 'models', 'respawn'].includes(mode));
const dir = mkdtempSync(join(tmpdir(), 'city-check-'));
let tab;
try {
  const root = new URL('../', import.meta.url);
  for (const name of readdirSync(root)) {
    if (/\.(luau|css|js|html|svg|png|webp)$/.test(name))
      symlinkSync(new URL(name, root), join(dir, name));
  }
  for (const name of ['interview', 'quests']) symlinkSync(new URL(name, root), join(dir, name));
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
  return {read(logs){lines.push(...logs.filter(line=>/CITY_(ITEM|MODEL|MENU)|MODEL_TEST|BARE /.test(line)))}};
 }`,
  );
  tab = await openTab({
    env: { ADDON: dir, WORLD: mode === 'respawn' ? resolve('baseplate.rbxlx') : world },
  });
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
  async function click(point) {
    for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
      await send('Input.dispatchMouseEvent', { type, ...point, button: 'left', clickCount: 1 });
      await wait(90);
    }
  }
  if (mode === 'respawn' || mode === 'life') {
    await seen('BARE CITY_READY');
    if (mode === 'respawn') await seen('CITY_MENU closed');
    await click(
      await read(`{
      const box=document.querySelector('canvas').getBoundingClientRect();
      ({x:box.left+box.width/2, y:box.top+box.height/2})
    }`),
    );
  }
  if (mode === 'respawn') {
    let clicks = 0;
    async function clickButton(name) {
      const prefix = `BARE button ${++clicks} ${name} `;
      await command(
        `local menu=game.CoreGui.RobloxGui.SettingsClippingShield.SettingsShield
        task.wait(0.6)
        for _,button in menu:GetDescendants() do
          if button:IsA("GuiButton") and button.Name=="${name}" then
            if button.Name=="MenuButton" and button.ButtonText.Text~="Respawn" then continue end
            local center=button.AbsolutePosition-menu.AbsolutePosition+button.AbsoluteSize/2
            print("BARE button",${clicks},button.Name,center.X,center.Y)
          end
        end`,
        false,
      );
      await seen(prefix);
      const point = await read(`{
        const [dx,dy]=lines.find(line=>line.includes('${prefix}')).split(' ').slice(-2).map(Number);
        const canvas=document.querySelector('canvas'), box=canvas.getBoundingClientRect();
        const x=box.left+dx,y=box.top+dy;
        document.elementFromPoint(x,y)===canvas && {x,y}
      }`);
      assert(point, `${name} must be reachable through the editor`);
      await click(point);
    }
    async function openReset() {
      await key('Escape', 'Escape', 27);
      await until("!!document.querySelector('#planner.game-menu')", 'open game menu');
      await clickButton('MenuButton');
    }
    await openReset();
    await clickButton('DontResetCharacterButton');
    await wait(700);
    if (await read("!!document.querySelector('#planner.game-menu')"))
      await key('Escape', 'Escape', 27);
    await until("!document.querySelector('#planner.game-menu')", 'cancel reset');
    assert.equal(await read('lines.some(line=>line.includes("CITY_DIED"))'), false);
    for (let n = 1; n <= 2; n++) {
      await command(
        `local player=game.Players:GetPlayers()[1]
        local old=player.Character
        player.CharacterAdded:Once(function(new)
          print("BARE fresh",new~=old,new.Humanoid.Health)
        end)`,
      );
      if (n === 2)
        await send('Emulation.setDeviceMetricsOverride', {
          width: 1440,
          height: 920,
          deviceScaleFactor: 1,
          mobile: false,
        });
      await openReset();
      await clickButton('ResetCharacterButton');
      await seen('server Output BARE CITY_DIED', n);
      await seen('server Output BARE fresh true 100', n);
      await seen('BARE CITY_READY', n + 1);
      await until("!document.querySelector('#planner.game-menu')", 'return to play');
      await command(
        `local character=game.Players.LocalPlayer.Character
        local root=character.HumanoidRootPart
        local start=root.Position
        while (root.Position-start).Magnitude<6 do task.wait() end
        print("BARE moved",workspace.CurrentCamera.CameraSubject==character.Humanoid,character.Humanoid.Health)`,
        false,
      );
      const walk = { code: 'KeyW', key: 'w', windowsVirtualKeyCode: 87 };
      await send('Input.dispatchKeyEvent', { type: 'keyDown', ...walk });
      await seen('BARE moved true 100', n);
      await send('Input.dispatchKeyEvent', { type: 'keyUp', ...walk });
    }
    assert.equal(await read('lines.filter(line=>line.includes("CITY_DIED")).length'), 2);
    assert.equal(await read('lines.filter(line=>line.includes("oof ended running")).length'), 2);
    await tab.keep('respawn-menu');
  } else if (mode === 'life') {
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

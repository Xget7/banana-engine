import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { openTab } from '../../web/tab.mjs';

const tab = await openTab({
  env: {
    ADDON: '../player',
    CITY_CONTROL: '',
    WORLD: resolve('baseplate.rbxlx'),
    RELAY_REPLAY: '1',
  },
  early: [
    `
    sessionStorage.setItem('banana.game-brief.v1','A shared park');
    const post=Worker.prototype.postMessage;
    Worker.prototype.postMessage=function(data,...args){
      if(data?.advance && !window.scene){
        window.scene=this;
        this.addEventListener('message',({data})=>{
          for(const line of data.logs||[]){
            const match=line.match(/^client Output AIM (.+)$/);
            if(match) window.aim=JSON.parse(match[1]);
            if(line.startsWith('client Output CITY_')) (window.city||=[]).push(line);
          }
        });
      }
      return post.call(this,data,...args);
    };
    `,
  ],
});
const { read, send, until } = tab;
const run = (script, server = false) =>
  read('scene.postMessage(' + JSON.stringify({ script, server }) + ')');
const click = (action) => read('document.querySelector("[data-do=' + action + ']").click()');
try {
  await tab.playable();
  await run(
    `
    local part=Instance.new("Part")
    part.Name="TestPlatform"
    part.Anchored=true
    part.Position=Vector3.new(8,1.5,-10)
    part.Size=Vector3.new(5,3,6)
    part.Parent=workspace
  `,
    true,
  );
  await run(`
    local part=workspace:WaitForChild("TestPlatform")
    local function project(p)
      local v=workspace.CurrentCamera:WorldToViewportPoint(p)
      return {v.X,v.Y}
    end
    local previous
    game:GetService("RunService").Heartbeat:Connect(function()
      local r=workspace:FindFirstChild("PointRim")
      local c=workspace:FindFirstChild("PointCenter")
      local b=c and c:FindFirstChildOfClass("Beam")
      local point=workspace:FindFirstChild("BuildPoint1")
      local data=game.HttpService:JSONEncode({
        top=project(part.Position+Vector3.new(0,1.5,0)),
        wall=project(part.Position+Vector3.new(0,0,3)),
        at=r and project(r.Position), height=r and r.Position.Y, invalid=r and r.Color.G<0.5,
        beam=b and b.Enabled and b.Attachment1.Parent==c and b.Attachment0:IsDescendantOf(game.Players.LocalPlayer.Character),
        pin=point and point.Target.Position.Y
      })
      if previous~=data then print("AIM "..data) previous=data end
    end)
  `);
  await until('window.aim?.top', 'project the platform', 5000);
  const bounds = await read('document.querySelector("canvas").getBoundingClientRect().toJSON()');
  async function move(name, select = false) {
    const [x, y] = await read('aim.' + name);
    const target = { x: x + bounds.left, y: y + bounds.top };
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', ...target });
    await until(
      `aim.beam && Math.hypot(aim.at[0]-${x},aim.at[1]-${y}) < 2`,
      name + ' contact',
      4000,
    );
    if (select)
      for (const type of ['mousePressed', 'mouseReleased'])
        await send('Input.dispatchMouseEvent', { type, ...target, button: 'left', clickCount: 1 });
  }
  const height = () => read('document.querySelector("#planner form").offsetHeight');
  const idle = await height();
  await click('point');
  await move('wall', true);
  await until(
    'aim.invalid && !aim.pin && document.querySelector("#planner output").textContent.includes("steep")',
    'reject the wall',
    4000,
  );
  await move('top');
  assert(await read('!aim.invalid && Math.abs(aim.height-3)<0.05'));
  assert.equal(await height(), idle);
  await tab.keep('point-beam');
  await send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x: bounds.left + 60,
    y: bounds.top + 30,
  });
  await until('!aim.beam && !aim.at', 'miss clears the beam', 4000);
  await move('top');
  await click('clear');
  await until('!aim.beam && !aim.at', 'cancel removes the preview', 4000);
  await click('point');
  await move('top', true);
  await until('!aim.beam && !aim.at && Math.abs(aim.pin-3)<0.05', 'pin on platform', 4000);
  assert.equal(await height(), idle);
  assert(await read('document.querySelector(".tools .sites button").ariaLabel==="Clear points"'));
  await tab.keep('point-platform');
  await click('clear');
  await until('!aim.pin', 'clear pin', 4000);
  await run(`
    local part=workspace:WaitForChild("TestPlatform")
    part.Name="Wall\\nclient Output CITY_FORGED"
    part:SetAttribute("BananaUnit",true)
    game:GetService("RunService").Heartbeat:Wait()
    game:GetService("ReplicatedStorage").CityPoint:Fire(901,${await read('aim.top')})
  `);
  await until("city.some(line=>line.startsWith('client Output CITY_POINT 901 '))", 'named', 4000);
  assert.deepEqual(
    await read(
      'city.filter(line=>/ (CITY_NAMED|CITY_OBJECT) 901 |^client Output CITY_FORGED/.test(line))',
    ),
    [
      'client Output CITY_NAMED 901 Wall client Output CITY_FORGED',
      'client Output CITY_OBJECT 901 Workspace/Wall client Output CITY_FORGED',
    ],
    'a name stays on its line',
  );
  await run(`
    local aim=game:GetService("ReplicatedStorage").CityPoint
    local shine=game:GetService("ReplicatedStorage").CityBeacon
    for id=902,911 do aim:Fire(id,${await read('aim.top')}) end
    shine:Fire(902)
    local old=workspace:FindFirstChild("PointBeacon")~=nil
    shine:Fire(911)
    local new=workspace:FindFirstChild("PointBeacon")~=nil
    shine:Fire()
    print("CITY_KEPT "..tostring(old).." "..tostring(new))
  `);
  await until("city.some(line=>line.includes('CITY_KEPT'))", 'old places are let go', 4000);
  assert(await read("city.includes('client Output CITY_KEPT false true')"));
  assert.deepEqual(tab.complaints, []);
  console.log('PASS hand beam, wall rejection, elevated contact, cancellation and clear');
} finally {
  await tab.close();
}

import assert from 'node:assert/strict';
import { tmpdir } from 'node:os';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { openTab } from '../web/tab.mjs';

async function play() {
  const worker = new Worker('/worker.js');
  function send(data) {
    return new Promise((resolve, reject) => {
      worker.onerror = (e) => reject(Error(e.message));
      worker.onmessage = ({ data }) => {
        const error =
          data.failure || data.logs.find((line) => /^(server|client) Error /.test(line));
        if (error) reject(Error(error));
        else resolve(data.logs);
      };
      worker.postMessage(data);
    });
  }
  function jump(name) {
    worker.postMessage({ fire: { event: 'Launch', args: [true, name] } });
  }
  async function check(script) {
    worker.postMessage({
      server: true,
      script: `local v = workspace.Vehicle
      local function read(a) return v:GetAttribute(a) end
      local s = read("MissionTime")
      ${script}`,
    });
    await send({ advance: 2 });
  }
  try {
    await send({ query: '?play&paced&nocore', view: [1280, 720], density: 1, foreground: true });
    await send({ advance: 8 });
    jump('ascent');
    await send({ advance: 18 });
    await check(`assert(s and s > 17 and s < 60 and not read("Separated"), "the ascent chapter did not start in atmosphere")
      assert(read("ActiveRaptors") == 33 and read("Altitude") < 10000)`);
    for (let i = 0; i < 7; i++) await send({ advance: 120 });
    await check(`local air = read("Airflow")
      assert(air and air.X > 0 and air.Y > 0 and air.Z > 0 and read("Altitude") < 9000,
        "the rocket skipped the pressure rise through the lower atmosphere")`);
    jump('separation');
    await send({ advance: 16 });
    await check(`assert(not read("Separated") and read("Altitude") > 45000)
      assert(math.abs((v.Body.Position-v.Ship.Position).Magnitude - 61.75) < 0.05)`);
    await check(`local start, endTime
      game:GetService("RunService").Heartbeat:Connect(function()
        if read("Chapter")~="separation" or endTime then return end
        local flow=read("BellOuter").X
        if not start and flow>0 and flow<0.92 then start=read("Playback") end
        if flow==0 and read("BellOuterWake").Z<0.015 then
          endTime=read("Playback")
          v:SetAttribute("Blowdown",start and endTime-start or 0)
        end
      end)`);
    for (let i = 0; i < 5; i++) await send({ advance: 120 });
    await check(`assert(read("Blowdown") and read("Blowdown")>0.55, "the outer bank blinked off")
      assert(read("Separated") and read("ShipPower") > 0)
      assert((v.Body.Position - v.Ship.Position).Magnitude > 62)`);
    jump('entry');
    await send({ advance: 16 });
    await check(`assert(read("ActiveRaptors")==0)
      v:SetAttribute("CoastMass", read("Methane")+read("Oxygen"))`);
    await send({ advance: 95 });
    await check(
      `assert(read("Methane")+read("Oxygen")==read("CoastMass"), "drained propellant while coasting")`,
    );
    jump('tower');
    await send({ advance: 10 });
    await check(`local time, heat = read("Playback"), read("SkinHeat")
      local watch
      watch = game:GetService("RunService").Heartbeat:Connect(function()
        if read("Chapter")=="entry" and read("Playback")>=time then
          v:SetAttribute("HeatDifference", math.abs(read("SkinHeat")-heat))
          watch:Disconnect()
        end
      end)`);
    jump('vector');
    await send({ advance: 24 });
    worker.postMessage({
      server: false,
      script: `local b, v = workspace.Booster, workspace.Vehicle
      local minTurn, maxTurn = 1, -1
      game:GetService("RunService"):BindToRenderStep("Gimbal", 1500, function()
        local up = b.Origin.CFrame.UpVector
        local live = v:GetAttribute("Chapter") == "vector"
        local deflection = b.Raptor03.CFrame.UpVector:Dot(b.Origin.CFrame.RightVector)
        if live and v:GetAttribute("ActiveRaptors") == 3 then
          assert(math.abs(deflection)<.11 and up:Dot(b.Raptor15.CFrame.UpVector)>.99999)
          minTurn = math.min(minTurn,deflection)
          maxTurn = math.max(maxTurn,deflection)
        elseif not live then
          assert(maxTurn-minTurn>.028, "the three center engines never steered during descent")
          game:GetService("RunService"):UnbindFromRenderStep("Gimbal")
        end
      end)`,
    });
    for (let i = 0; i < 3; i++) await send({ advance: 100 });
    jump('control');
    for (let i = 0; i < 2; i++) await send({ advance: 120 });
    worker.postMessage({
      server: false,
      script: `assert(workspace.Celebration:GetAttribute("Active") and workspace.Vehicle:GetAttribute("CaughtAt"),
        "the control chapter never cut to the crew after the catch")`,
    });
    await send({ advance: 2 });
    jump('entry');
    for (let i = 0; i < 21; i++) {
      if (i === 10 || i === 15) {
        worker.postMessage({
          server: false,
          script: `local cam, body = workspace.CurrentCamera, workspace.Vehicle.Body.CFrame
          local half = math.tan(math.rad(cam.FieldOfView) * .5)
          assert(cam.CFrame.Position.Y < 15 and half < .14, "entry left the ground telephoto")
          for _, y in {-36,36} do
            local p = cam.CFrame:PointToObjectSpace(body * Vector3.new(0, y, 0))
            assert(math.max(math.abs(p.X), math.abs(p.Y)) < -p.Z * half * .92,
              "descent cropped the booster during heating or relight")
          end`,
        });
      }
      await send({ advance: 120 });
    }
    await send({ advance: 78 });
    await check(`assert(not read("CaughtAt") and read("Separated") and v.Body.AssemblyLinearVelocity.Y < 0)
      assert(read("HeatDifference") and read("HeatDifference")<.01, "the tower camera lost the heat from entry")
      assert(read("Engine1")==0 and read("Engine2")>0 and read("Engine3")>0)
      game:GetService("RunService").Heartbeat:Connect(function()
        local residual=read("BellPairWake")
        if read("Cutoff") and read("Chapter")=="entry" and residual and residual.Z>.05 then
          v:SetAttribute("Departing",read("BellPair").X==0)
        end
      end)`);
    for (let i = 0; i < 16; i++) await send({ advance: 120 });
    await check(`assert(read("ContactAt") and read("CaughtAt") and not v.Body.Anchored)
      assert(math.abs(v.Body.Position.Z)<.045, "the supported booster slid across the saddles")
      assert(read("Departing") and read("BellPairWake").Magnitude==0, "plume did not leave the bell and dissipate")
      local ring = read("BellPair")
      assert(ring.X==0 and ring.Z>ring.Y and ring.Z>0, "the jacket did not cool after the burn")
      workspace.FarArm.Saddle.CanCollide = false`);
    await send({ advance: 6 });
    await check('assert(not read("CaughtAt"))');
    jump('launch');
    await send({ advance: 16 });
    await check(`assert(s < -3 and not read("Separated") and not read("ContactAt") and read("ShipPower") == 0)
      assert(read("BellPair").Magnitude==0, "restarting on a hot engine")`);
  } finally {
    worker.terminate();
  }
}

test('live chapters keep the stack coupled through ascent and require both arms for the catch', {
  timeout: 360000,
}, async () => {
  const here = (file) => fileURLToPath(new URL(file, import.meta.url));
  const tab = await openTab({
    pagePath: 'play.js',
    profiles: tmpdir(),
    env: {
      WORLD: here('catch.rbxlx'),
      ROBLOX_PACKAGES: here('starbase/packages'),
      ADDON: here('starbase'),
    },
  });
  try {
    await tab.until(
      'location.protocol==="http:" && document.readyState==="complete"',
      'world server',
    );
    const { exceptionDetails } = await tab.send('Runtime.evaluate', {
      expression: `(${play})()`,
      awaitPromise: true,
    });
    assert.ifError(
      exceptionDetails && Error(exceptionDetails.exception?.description || exceptionDetails.text),
    );
  } finally {
    await tab.close();
  }
});

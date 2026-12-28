import assert from 'node:assert/strict';
import { tmpdir } from 'node:os';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { openTab } from '../web/tab.mjs';

async function fly() {
  const worker = new Worker('/worker.js');
  function send(message) {
    return new Promise((resolve, reject) => {
      worker.onerror = (event) => reject(Error(event.message));
      worker.onmessage = ({ data }) => {
        const error =
          data.failure || data.logs.find((line) => /^(server|client) Error /.test(line));
        if (error) reject(Error(error));
        else resolve(data.logs);
      };
      worker.postMessage(message);
    });
  }
  async function advance(steps) {
    for (let n = steps; n > 0; n -= 120) await send({ advance: Math.min(n, 120) });
  }
  async function verify(assertions) {
    worker.postMessage({
      server: true,
      script: `local ship = workspace.Vehicle
      local body = ship.Body
      local stage = ship.Ship
      local function read(name) return ship:GetAttribute(name) end
      ${assertions}`,
    });
    await send({ advance: 1 });
  }
  async function audience(celebrating) {
    worker.postMessage({
      server: false,
      script: `local hall=workspace.Celebration.Room.Hall
        assert((hall.Transparency==0)==${celebrating})
        assert(((workspace.CurrentCamera.CFrame.Position-hall.Position).Magnitude<140)==${celebrating})`,
    });
    await send({ advance: 1 });
  }
  await send({ query: '?play&paced&nocore', view: [1280, 720], density: 1, foreground: true });
  await advance(244);
  await verify(`assert(read("ActiveRaptors")==33 and body.Position.Y>49)
    ship:SetAttribute("InitialFuel",read("Methane"))
    ship:SetAttribute("InitialShipFuel",read("ShipMethane"))
    ship:SetAttribute("InitialMass",read("Mass"))`);
  await advance(460);
  await verify(`assert(read("ActiveRaptors")==3 and not read("Separated"))
    assert(read("ShipPower")>0 and read("ShipMethane")<read("InitialShipFuel"))
    assert(read("Mass")<read("InitialMass") and read("Mass")>read("ShipMass"))
    assert(math.abs((body.Position-stage.Position).Magnitude-61.75)<0.1)`);
  await advance(18);
  await verify(`assert(read("Separated") and not body.Anchored and not stage.Anchored)
    assert(stage.AssemblyLinearVelocity.Y>0 and read("ShipPower")>0)
    assert((stage.AssemblyLinearVelocity-body.AssemblyLinearVelocity):Dot(body.CFrame.UpVector)>0)`);
  await advance(125);
  await verify(`assert((stage.Position-body.Position).Magnitude>80)
    assert(read("Methane")<read("InitialFuel") and read("Oxygen")>0)`);
  await advance(360);
  await verify('assert(read("ActiveRaptors")==13 and body.AssemblyLinearVelocity.Y<0)');
  await advance(231);
  await verify('assert(read("ActiveRaptors")==3 and not read("CaughtAt"))');
  worker.postMessage({
    server: false,
    script: `local pad = workspace.NearArm.Saddle
      local home = pad.Position.Y
      game:GetService("RunService"):BindToRenderStep("Contact", 1500, function()
        if pad.CanCollide and pad.Position.Y < home - 0.001 then
          local foot = workspace.Booster:GetPivot() * Vector3.new(0, 27, 6)
          local gap = foot.Y - pad.Position.Y - pad.Size.Y / 2
          assert(math.abs(gap) < 0.04, tostring(gap))
        end
      end)`,
  });
  await advance(480);
  const supported = `assert(read("Cutoff") and read("Power")==0 and not body.Anchored)
    assert(read("CaughtAt") and read("CaughtAt")>read("Cutoff"))
    assert(math.abs(body.Position.Y-read("CatchHeight"))<0.2, tostring(body.Position))
    for sign, pad in pairs({[1]=workspace.NearArm.Saddle, [-1]=workspace.FarArm.Saddle}) do
      local foot = pad.CFrame:PointToObjectSpace(body.CFrame * Vector3.new(0, 27, 6 * sign))
      assert(math.abs(foot.Z)+0.418 < pad.Size.Z/2 and math.abs(foot.Y-pad.Size.Y/2)<0.025, tostring(foot))
    end`;
  await verify(supported);
  async function replay(key, mode) {
    worker.postMessage({ key, down: true });
    worker.postMessage({ key, down: false });
    await advance(60 * 23);
    await verify(`assert(read("Mode")=="${mode}" and read("Separated") and not read("CaughtAt"))`);
  }
  await replay('KeyF', 'lean');
  await verify(`assert(read("Methane")<0.001 and read("Oxygen")>0 and read("Power")==0)
    assert(read("Cutoff")<22)`);
  await advance(604);
  await verify('assert(body.Position.Y<40 and not read("CaughtAt"))');
  await audience(false);
  await replay('KeyX', 'out');
  await verify(`assert(read("Engine3")==0 and read("Engine1")>0 and read("Engine2")>0)
    assert(read("ActiveRaptors")==9)`);
  await advance(604);
  await verify(supported);
  await audience(true);
  await replay('KeyM', 'miss');
  await advance(604);
  await verify('assert(body.Position.X>10 and body.Position.Y<40 and not read("CaughtAt"))');
  await audience(false);
  await replay('KeyR', 'normal');
  await advance(604);
  await verify(supported);
  await audience(true);
  worker.postMessage({ key: 'KeyC', down: true });
  worker.postMessage({ key: 'KeyC', down: false });
  await advance(4);
  await audience(false);
  await verify('workspace.NearArm.Saddle.CanCollide = false');
  await advance(3);
  await verify('assert(not read("CaughtAt"))');
  await verify('workspace.FarArm.Saddle.CanCollide = false');
  await advance(120);
  await verify('assert(body.Position.Y<read("CatchHeight")-4 and not read("CaughtAt"))');
  worker.terminate();
  return true;
}

test('Super Heavy separates, burns propellant and needs both alignment and support to stay on the tower', {
  timeout: 360000,
}, async () => {
  const tab = await openTab({
    pagePath: 'play.js',
    profiles: tmpdir(),
    env: {
      ROBLOX_PACKAGES: fileURLToPath(new URL('starbase/packages', import.meta.url)),
      WORLD: fileURLToPath(new URL('catch.rbxlx', import.meta.url)),
    },
  });
  try {
    await tab.until(
      'location.protocol==="http:" && document.readyState==="complete"',
      'world server',
    );
    const { result, exceptionDetails } = await tab.send('Runtime.evaluate', {
      expression: '(' + fly.toString() + ')()',
      awaitPromise: true,
      returnByValue: true,
    });
    assert.ifError(
      exceptionDetails && Error(exceptionDetails.exception?.description || exceptionDetails.text),
    );
    assert.equal(result.value, true);
  } finally {
    await tab.close();
  }
});

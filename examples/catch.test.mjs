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
  await send({ query: '?play&paced&nocore', view: [1280, 720], density: 1, foreground: true });
  await advance(240);
  await verify(`assert(not read("Separated") and body.Position.Y > 90)
    assert(math.abs((body.Position-stage.Position).Magnitude-61.75)<0.1)
    ship:SetAttribute("InitialFuel",read("Methane"))`);
  await advance(360);
  await verify(`assert(read("Separated") and not body.Anchored and not stage.Anchored)
    assert(stage.Position.Y-body.Position.Y>150 and stage.AssemblyLinearVelocity.Y>0)
    assert(read("Methane")<read("InitialFuel") and read("Oxygen")>0)`);
  await advance(1280);
  const supported = `assert(read("Cutoff") and read("Power")==0 and not body.Anchored)
    assert(math.abs(body.Position.Y-54)<0.2, tostring(body.Position))`;
  await verify(supported);
  async function replay(key, mode) {
    worker.postMessage({ key, down: true });
    worker.postMessage({ key, down: false });
    await advance(60 * 17);
    await verify(`assert(read("Mode")=="${mode}" and read("Separated"))`);
  }
  await replay('KeyF', 'lean');
  await verify(`assert(read("Methane")<0.001 and read("Oxygen")>0 and read("Power")==0)
    assert(read("Cutoff")<16)`);
  await advance(540);
  await verify('assert(body.Position.Y<40)');
  await replay('KeyX', 'out');
  await verify('assert(read("Engine3")==0 and read("Engine1")>0 and read("Engine2")>0)');
  await advance(540);
  await verify(supported);
  await replay('KeyM', 'miss');
  await advance(540);
  await verify('assert(body.Position.X>10 and body.Position.Y<40)');
  await replay('KeyR', 'normal');
  await advance(540);
  await verify(supported);
  await verify(`workspace.NearArm.Saddle.CanCollide = false
    workspace.FarArm.Saddle.CanCollide = false`);
  await advance(120);
  await verify('assert(body.Position.Y<50)');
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

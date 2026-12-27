import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';

const probe = resolve(process.env.BANANA_ENGINE_PROBE || 'engine/probe.mjs');
const place = readFileSync(new URL('../web/baseplate.rbxlx', import.meta.url));
const packages = resolve(
  process.env.ROBLOX_PACKAGES ||
    join(homedir(), 'Library/Application Support/Rook/content/packages'),
);
const server = `assert(game:GetService("RunService"):IsServer())
assert(workspace.Baseplate.Anchored)
return true`;
const client = `assert(game:GetService("RunService"):IsClient())
assert(workspace.Baseplate.Size.X == 512)
return true`;

function run(t, version, check, serverCheck = server, input = place, env = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'banana-engine-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const args = [probe, version, 'server.luau'];
  writeFileSync(join(dir, 'server.luau'), serverCheck);
  if (check) {
    writeFileSync(join(dir, 'client.luau'), check);
    args.push('client.luau');
  }
  const result = spawnSync(process.execPath, args, {
    input,
    cwd: dir,
    env,
    encoding: 'utf8',
    timeout: 30000,
    killSignal: 'SIGKILL',
  });
  assert.ifError(result.error);
  return result;
}

function runGameScripts(t, script) {
  const localScript = `local function check()
${script}
end
script:SetAttribute("Passed", check())
`;
  const input = place.toString('utf8').replace('</roblox>', `
<Item class="StarterPlayer">
  <Item class="StarterPlayerScripts">
    <Item class="LocalScript">
      <Properties>
        <string name="Name">GameScriptProbe</string>
        <ProtectedString name="Source"><![CDATA[${localScript}]]></ProtectedString>
      </Properties>
    </Item>
  </Item>
</Item>
</roblox>`);
  const checkClient = `
    local player = game:GetService("Players").LocalPlayer
    local probe = player:WaitForChild("PlayerScripts"):WaitForChild("GameScriptProbe")
    return probe:GetAttribute("Passed") == true
  `;
  return run(t, 'banana-probe-v1', checkClient, script, input);
}

test('a baseplate is readable on both sides of a disposable simulation', (t) => {
  for (const script of [undefined, client]) {
    const out = run(t, 'banana-probe-v1', script);
    assert.equal(out.status, 0, out.stderr);
    assert.equal(
      out.stdout.trimEnd().split('\n').at(-1),
      `banana-probe-v1 behavior=passed steps=180 server=passed${script ? ' client=passed' : ''}`,
    );
  }
});

test('headless replay mounts local font packages for text measurement on both sides', {
  skip: !existsSync(packages),
}, (t) => {
  const script = readFileSync(new URL('./fixtures/headless-fonts.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', script, script, place, { ROBLOX_PACKAGES: packages });
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('font measurement fails without mounted packages', (t) => {
  const script = readFileSync(new URL('./fixtures/headless-fonts.luau', import.meta.url), 'utf8');
  const empty = mkdtempSync(join(tmpdir(), 'banana-packages-'));
  t.after(() => rmSync(empty, { recursive: true, force: true }));
  const out = run(t, 'banana-probe-v1', undefined, script, place, { ROBLOX_PACKAGES: empty });
  assert.notEqual(out.status, 0);
  assert.match(out.stderr, /mounted font has no extent for a single glyph/);
});

test('a failed client assertion or unknown protocol cannot produce approval', (t) => {
  for (const [version, script, reason] of [
    ['banana-probe-v1', 'error("client condition failed")', /client condition failed/],
    ['banana-probe-v2', client, /expected banana-probe-v1/],
  ]) {
    const out = run(t, version, script);
    assert.equal(out.status, 1);
    assert.doesNotMatch(out.stdout, /behavior=passed/);
    assert.match(out.stderr, reason);
  }
});

for (const fixture of ['raycast', 'assembly-velocity', 'shapecast', 'contacts', 'smooth-damp']) {
  test(`${fixture} matches analytic expectations on both sides`, (t) => {
    const script = readFileSync(new URL(`./fixtures/${fixture}.luau`, import.meta.url), 'utf8');
    const blank =
      '<roblox version="4"><Item class="Workspace" referent="W"><Properties><string name="Name">Workspace</string></Properties></Item></roblox>';
    const side = (name) => `assert(game:GetService("RunService"):Is${name}())\n${script}`;
    const out = run(t, 'banana-probe-v1', side('Client'), side('Server'), blank);
    assert.equal(out.status, 0, out.stderr);
    assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
  });
}

test('server impulses conserve linear and angular momentum on a free cube', (t) => {
  const script = readFileSync(new URL('./fixtures/impulse.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', undefined, script);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed/);
});

test('server and client retain separate histories after the host drains output', (t) => {
  const check = readFileSync(new URL('./fixtures/log-history.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', check, check);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('ClearOutput cannot conceal a structured error from the host', (t) => {
  const out = run(
    t,
    'banana-probe-v1',
    undefined,
    `
    local s = game:GetService("LogService")
    task.spawn(function() s:Error("blocked {code}", {code = 42}) end)
    s:ClearOutput()
    assert(#s:GetLogHistory() == 0)
    return true
  `,
  );
  assert.notEqual(out.status, 0);
  assert.doesNotMatch(out.stdout, /behavior=passed/);
  assert.match(out.stderr, /server Error blocked 42/);
});

test('part pairs respect WorldRoot isolation and client write restrictions', (t) => {
  const check = readFileSync(new URL('./fixtures/world-root-pairs.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', check, check);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('navigation detours around a wall and reports waypoint event indices on both sides', (t) => {
  const check = readFileSync(new URL('./fixtures/navigation.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', check, check);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('storage snapshots, queue priority, sorted results and client access are isolated', (t) => {
  const check = readFileSync(new URL('./fixtures/storage-pages.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', check, check);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('server kick removes the client and emits one creator kick event', (t) => {
  const check = readFileSync(new URL('./fixtures/player-kick.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', client, check);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

for (const [fixture, behavior] of [
  [
    'basepart-geometry',
    'rotated part surface, resize and inertia queries agree on the server and client',
  ],
  [
    'animator-tracks',
    'track lookup respects load order, animator identity, destruction and plugin access',
  ],
  [
    'navigation-events',
    'a failed route search retains the obstruction without activating path events',
  ],
  [
    'navigation-refresh',
    'a successful overlapping search releases a retained obstruction exactly once',
  ],
  [
    'camera-subject',
    'the camera retains its subject through replicated removal until a replacement arrives',
  ],
  ['instance-apis', 'selector scopes, property overrides and styled signals stay independent'],
  ['humanoid-apis', 'R6 and R15 limb queries and movement remain isolated'],
  [
    'terrain-channels',
    'terrain channel writes preserve water and reject malformed updates atomically',
  ],
]) {
  test(behavior, (t) => {
    const check = readFileSync(new URL(`./fixtures/${fixture}.luau`, import.meta.url), 'utf8');
    const out = fixture === 'animator-tracks'
      ? runGameScripts(t, check)
      : run(t, 'banana-probe-v1', check, check);
    assert.equal(out.status, 0, out.stderr);
    assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
  });
}

test('Studio physics inputs stay isolated and incomplete captures cannot pass', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'banana-studio-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const dest = join(dir, 'capture');
  const generate = (...args) =>
    spawnSync(process.execPath, ['scripts/studio-physics.mjs', dest, ...args], {
      encoding: 'utf8',
    });
  assert.equal(generate().status, 0);
  assert.notEqual(generate().status, 0);
  const inputs = JSON.parse(readFileSync(join(dest, 'inputs.json')));
  assert.equal(inputs.length, 9);
  assert.notEqual(generate('--verify').status, 0);
  const expected = join(dest, 'expected', 'physics');
  mkdirSync(expected, { recursive: true });
  for (const { id } of inputs) {
    writeFileSync(
      join(expected, `${id}.txt`),
      `-- studio 0.0.0.0\n-- signals: immediate\nPASS ${id}\n`,
    );
  }
  assert.equal(generate('--verify').status, 0);
  writeFileSync(
    join(expected, 'contacts-client.txt'),
    '-- studio 0.0.0.0\n-- signals: immediate\nERROR failed\n',
  );
  assert.notEqual(generate('--verify').status, 0);
});

test('both sides create virtual input and unbinding a held client key cancels its action once', (t) => {
  const script = readFileSync(new URL('./fixtures/virtual-input.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', script, script);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('offline stores preserve large IDs, retry stale updates and reset between sessions', (t) => {
  const script = readFileSync(
    new URL('./fixtures/storage-roundtrip.luau', import.meta.url),
    'utf8',
  );
  for (let session = 0; session < 2; session++) {
    const out = run(t, 'banana-probe-v1', script, script);
    assert.equal(out.status, 0, out.stderr);
    assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
  }
});

test('audio filter response and wire transitions match on server and client', (t) => {
  const script = readFileSync(new URL('./fixtures/audio-graph.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', script, script);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

for (const fixture of ['path2d', 'shared-keys']) {
  test(`${fixture} preserves numeric boundaries in server and client WASM`, (t) => {
    const script = readFileSync(new URL(`./fixtures/${fixture}.luau`, import.meta.url), 'utf8');
    const out = run(t, 'banana-probe-v1', script, script);
    assert.equal(out.status, 0, out.stderr);
    assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
  });
}

test('destroyed hinges leave both attachments and drag scales with speed squared', (t) => {
  const script = readFileSync(
    new URL('./fixtures/attachment-lifecycle.luau', import.meta.url),
    'utf8',
  );
  const out = run(t, 'banana-probe-v1', script, script);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('loaded EditableMesh returns consistent surface IDs and weights on server and client', (t) => {
  const input = place
    .toString()
    .replace(
      '<Item class="Part"',
      '<Item class="EditableMesh" referent="M"><Properties><string name="Name">Mesh</string></Properties></Item><Item class="Part"',
    );
  const script = readFileSync(new URL('./fixtures/mesh-hit.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', script, script, input);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('server and client game scripts cannot serialize or deserialize instances', (t) => {
  const script = readFileSync(
    new URL('./fixtures/serialization-access.luau', import.meta.url),
    'utf8',
  );
  const out = runGameScripts(t, script);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('local mesh and image copies survive source destruction on server and client', (t) => {
  const script = readFileSync(new URL('./fixtures/local-assets.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', script, script);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

test('network replicators resolve the joined player in each WASM context', (t) => {
  const script = readFileSync(new URL('./fixtures/replicator.luau', import.meta.url), 'utf8');
  const out = run(t, 'banana-probe-v1', script, script);
  assert.equal(out.status, 0, out.stderr);
  assert.match(out.stdout, /behavior=passed steps=180 server=passed client=passed/);
});

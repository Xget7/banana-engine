import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { rgba } from '../../tab.mjs';
import { readable } from '../addon.mjs';
import { allowed, photograph } from '../photograph.mjs';
import { hud, lantern, late, model, parts, script } from './work.mjs';

const folder = mkdtempSync(join(realpathSync(tmpdir()), 'photo-test-'));
process.env.TMPDIR = folder;
const set = join(folder, 'banana-photos-');
const base = fileURLToPath(new URL('../../baseplate.rbxlx', import.meta.url));
const digest = () => createHash('sha256').update(readFileSync(base)).digest('hex');
const untouched = digest();
const file = (name, text) => {
  const path = join(folder, name);
  writeFileSync(path, text);
  return path;
};
const leftovers = () => ({
  processes: execFileSync('ps', ['-axwwo', 'command'], { encoding: 'utf8' })
    .split('\n')
    .filter((line) => line.includes(set)),
  folders: readdirSync(folder).filter((name) => name.startsWith('banana-photos-')),
});
const clean = () => {
  assert.deepEqual(leftovers(), { processes: [], folders: [] });
  assert.equal(digest(), untouched);
};
const everywhere = [0, 0, 640, 360];
const count = (png, match, [left, top, right, bottom] = everywhere) => {
  const pixels = rgba(png);
  let found = 0;
  for (let y = top; y < bottom; y++)
    for (let x = left, i = (y * 640 + left) * 4; x < right; x++, i += 4)
      if (match(pixels[i], pixels[i + 1], pixels[i + 2])) found++;
  return found;
};
const magenta = (r, g, b) => r > 200 && b > 200 && g < 120;
const green = (r, g, b) => g > 230 && r < 60 && b < 60;
const blue = (r, g, b) => b > 110 && b > r * 1.8 && b > g * 1.3;
const dark = (r, g, b) => Math.max(r, g, b) < 50;
const slot = (r, g, b) => Math.min(r, g, b) > 61 && Math.max(r, g, b) < 73;
const body = [280, 150, 360, 280];
const legs = [290, 240, 350, 275];
const hotbar = [280, 310, 360, 360];
const keep = (name, photos) => {
  if (!process.env.PHOTO_OUT) return;
  photos.forEach(({ png }, i) => {
    writeFileSync(join(process.env.PHOTO_OUT, `${name}-${i + 1}.png`), png);
  });
};
after(() => rmSync(folder, { recursive: true, force: true }));

test('the photographer gets the key for library models and no other secret', () => {
  const secrets = {
    ANTHROPIC_API_KEY: 'a',
    BANANA_SESSION_KEY: 'b',
    ROBLOX_OAUTH_CLIENT_SECRET: 'c',
    BANANA_DATABASE_URL: 'd',
  };
  const given = { PATH: '/bin', ROBLOX_OPEN_CLOUD_API_KEY: 'key' };
  assert.deepEqual(allowed({ ...given, ...secrets }), given);
});

test('four photos show the work, its HUD and what a script adds later', async () => {
  const work = file('gate.rbxmx', model(...parts(), late(), hud, lantern));
  const photos = await photograph({ place: base, model: work });
  keep('gate', photos);
  assert.equal(photos.length, 4);
  for (const [i, { png, width, height, at }] of photos.entries()) {
    assert.deepEqual([width, height], [640, 360]);
    assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [640, 360]);
    assert(at >= i + 1 && at < i + 1 + 3.1, `photo ${i + 1} at ${at}`);
    assert(count(png, green) > 2000, 'HUD');
    assert(count(png, blue) > 400, 'beam');
    assert(count(png, dark, body) > 1500, 'avatar');
    assert(count(png, slot, hotbar) > 400, 'hotbar');
  }
  assert.equal(count(photos[0].png, magenta), 0);
  for (const { png } of photos.slice(2)) assert(count(png, magenta) > 200, 'late object');
  clean();
});

test('the starter place casts sharp sun shadows', async () => {
  const camera = { position: [9, 9, 12], lookAt: [0, 3, 0], fov: 60 };
  const photos = await photograph({ place: base, shots: [{ t: 4, camera }] });
  keep('shadow', photos);
  const shaded = (r, g, b) => Math.max(r, g, b) < 60;
  assert(count(photos[0].png, shaded, [372, 215, 410, 245]) > 150, 'shadow beside the avatar');
  clean();
});

test('broken scripts and a place with no spawn still give photos', async () => {
  const empty = file(
    'empty.rbxlx',
    '<roblox version="4"><Item class="Workspace" referent="A"><Properties><string name="Name">Workspace</string></Properties></Item></roblox>',
  );
  const work = file(
    'broken.rbxmx',
    model(
      ...parts(300, 200),
      script('Syntax', 'local = nope('),
      script('Throws', 'error("broken on purpose")'),
      script('ThrowsHere', 'workspace.Nothing.Here = 1', 2),
      hud,
    ),
  );
  const photos = await photograph({ place: empty, model: work, shots: [{ t: 0.5 }, { t: 2 }] });
  keep('broken', photos);
  assert.equal(photos.length, 2);
  for (const { png } of photos) {
    assert(count(png, blue) > 400, 'beam');
    assert(count(png, green) > 2000, 'HUD');
  }
  clean();
});

test('a script that never yields ends at the deadline', async () => {
  const work = file('stuck.rbxmx', model(...parts(), script('Stuck', 'while true do end')));
  await assert.rejects(
    photograph({ place: base, model: work, deadline: 12_000 }),
    /No photos after 12 seconds/,
  );
  clean();
});

test('an abort at any moment stops at once and leaves nothing', async () => {
  const work = file('gate-again.rbxmx', model(...parts()));
  for (const ms of [0, 60, 700, 4000]) {
    const reason = Error('Closed the card');
    const stop = new AbortController();
    setTimeout(() => stop.abort(reason), ms);
    const began = Date.now();
    await assert.rejects(photograph({ place: base, model: work, signal: stop.signal }), reason);
    assert(Date.now() - began < ms + 4000);
    clean();
  }
  await assert.rejects(
    photograph({ place: base, signal: AbortSignal.abort(Error('Late')) }),
    /Late/,
  );
});

test('a given camera takes one photo and the player gets theirs back', async () => {
  const work = file('camera.rbxmx', model(...parts()));
  const camera = { position: [0, 30, -39], lookAt: [0, 0, -40] };
  const photos = await photograph({
    place: base,
    model: work,
    shots: [{ t: 0.5 }, { t: 1, camera }, { t: 1.5 }],
  });
  keep('camera', photos);
  const seen = photos.map(({ png }) => count(png, blue));
  assert(seen[1] > seen[0] * 1.2, String(seen));
  assert(Math.abs(seen[2] - seen[0]) < seen[0] * 0.1, String(seen));
});

test('bad orders and unreadable work are refused by name', async () => {
  await assert.rejects(photograph({ place: '/nowhere/world.rbxl' }), /ENOENT/);
  await assert.rejects(photograph({ place: base, shots: [] }), /one to four shots/);
  await assert.rejects(photograph({ place: base, shots: [{ t: 2 }, { t: 1 }] }), /Shot times/);
  await assert.rejects(
    photograph({ place: base, shots: [{ t: 1, camera: { position: [0, 1] } }] }),
    /A camera has/,
  );
  const work = file('empty.rbxmx', 'not a model');
  await assert.rejects(photograph({ place: base, model: work }), /The work did not load/);
  clean();
});

const world = (http, ...items) =>
  file(
    'world.rbxlx',
    readFileSync(base, 'utf8')
      .replace(
        '</roblox>',
        `<Item class="HttpService" referent="H"><Properties><string name="Name">HttpService</string><bool name="HttpEnabled">${http}</bool></Properties></Item></roblox>`,
      )
      .replace(
        '</Item>\n  <Item class="Lighting"',
        `${items.join('')}</Item>\n  <Item class="Lighting"`,
      ),
  );

test('an avatar that died before the work came stands beside it again', async () => {
  const deadly = script(
    'Once',
    `local players = game:GetService("Players")
players.RespawnTime = 60
local function fall(player)
  local character = player.Character or player.CharacterAdded:Wait()
  character:WaitForChild("Humanoid").Health = 0
end
players.PlayerAdded:Connect(fall)
for _, player in players:GetPlayers() do task.spawn(fall, player) end`,
  );
  const work = file('revived.rbxmx', model(...parts(), lantern));
  const [photo] = await photograph({
    place: world(false, deadly),
    model: work,
    shots: [{ t: 0.5 }],
  });
  keep('revived', [photo]);
  assert(count(photo.png, dark, legs) > 200, 'standing');
  assert(count(photo.png, slot, hotbar) > 400, 'hotbar');
});

test('a script reaches no address, even in a place that allows requests', async () => {
  let heard = 0;
  const near = createServer((_, res) => {
    heard++;
    res.end('secret');
  });
  await new Promise((open) => near.listen(0, '127.0.0.1', open));
  const port = near.address().port;
  const work = file(
    'curious.rbxmx',
    model(
      ...parts(),
      script(
        'Curious',
        `local http = game:GetService("HttpService")
local reached = false
for _, address in {
  "http://127.0.0.1:${port}/",
  "http://localhost:${port}/",
  "https://example.com/",
  "https://users.roblox.com/v1/users/1",
  "https://apis.roblox.com/cloud/v2/users/1",
} do
  if pcall(function() http:GetAsync(address) end) then reached = true end
  if pcall(function() http:PostAsync(address, "keys") end) then reached = true end
end
local screen = Instance.new("ScreenGui")
screen.Parent = game:GetService("Players"):GetPlayers()[1]:WaitForChild("PlayerGui")
local label = Instance.new("Frame")
label.Size = UDim2.fromOffset(400, 100)
label.BackgroundColor3 = reached and Color3.fromRGB(255, 0, 255) or Color3.fromRGB(0, 255, 0)
label.Parent = screen`,
      ),
    ),
  );
  const [photo] = await photograph({ place: world(true), model: work, shots: [{ t: 3 }] });
  near.close();
  keep('curious', [photo]);
  assert.equal(heard, 0);
  assert.equal(count(photo.png, magenta), 0);
  assert(count(photo.png, green) > 2000, 'every request was refused');
});

test('only content is read from Roblox', () => {
  for (const [method, url] of [
    ['GET', 'https://assetdelivery.roblox.com/v2/assetId/1818'],
    ['GET', 'https://fts.rbxcdn.com/v2/sc0/0b?encoding=zstd'],
    ['POST', 'https://assetdelivery.roblox.com/v1/assets/batch'],
    ['GET', 'https://avatar.roblox.com/v1/users/1/avatar'],
  ])
    assert(readable(method, url), url);
  for (const [method, url] of [
    ['POST', 'https://assetdelivery.roblox.com/v2/assetId/1818'],
    ['GET', 'https://users.roblox.com/v1/users/1'],
    ['GET', 'https://apis.roblox.com/asset-delivery-api/v1/assetId/1'],
    ['GET', 'https://rbxcdn.com.example.com/x'],
    ['GET', 'http://127.0.0.1:4197/world'],
  ])
    assert(!readable(method, url), url);
});

test('nothing outlives a host that is killed', async () => {
  const work = file('orphan.rbxmx', model(...parts()));
  const host = spawn(
    process.execPath,
    [fileURLToPath(new URL('../photograph.mjs', import.meta.url)), base, '--model', work],
    { stdio: 'ignore' },
  );
  for (
    const end = Date.now() + 10_000;
    !leftovers().processes.some((line) => line.includes('--type=renderer'));
    await wait(50)
  )
    assert(Date.now() < end, 'the browser started');
  host.kill('SIGKILL');
  const left = () => Object.values(leftovers()).flat();
  for (const end = Date.now() + 8000; left().length; await wait(50))
    assert(Date.now() < end, String(left()));
});

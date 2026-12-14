// Test actual submitted geometry, including transfer of a mesh's levels
// through the worker. All three scenes use the same camera and avatar.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const lab = fileURLToPath(new URL('../../', import.meta.url));
const temp = mkdtempSync(join(tmpdir(), 'graphics-lod-'));
const packages = join(temp, 'packages');
const world = join(temp, 'lod.rbxlx');
const base = readFileSync(join(lab, 'baseplate.rbxlx'), 'utf8');
// A square split around its centre at L0 and along a diagonal at L1.
function mesh() {
  const header = Buffer.alloc(16);
  header.writeUInt16LE(16);
  header[2] = 32;
  header[3] = 12;
  header.writeUInt16LE(4, 4);
  header.writeUInt16LE(3, 6);
  header.writeUInt32LE(5, 8);
  header.writeUInt32LE(6, 12);
  const vertices = Buffer.alloc(5 * 32);
  [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
    [0, 0],
  ].forEach(([x, y], i) => {
    vertices.writeFloatLE(x, i * 32);
    vertices.writeFloatLE(y, i * 32 + 4);
    vertices.writeFloatLE(1, i * 32 + 20);
  });
  const indices = Buffer.alloc(21 * 4);
  [0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4, 0, 1, 2, 0, 2, 3, 0, 4, 6].forEach((v, i) => {
    indices.writeUInt32LE(v, i * 4);
  });
  return Buffer.concat([Buffer.from('version 3.00\n'), header, vertices, indices]);
}
// A single-level v2 grid. Every detail level beyond this source must
// have been generated during import. Boundary vertices stay locked.
function grid(side = 24) {
  const n = side + 1,
    header = Buffer.alloc(12);
  header.writeUInt16LE(12);
  header[2] = 32;
  header[3] = 12;
  header.writeUInt32LE(n * n, 4);
  header.writeUInt32LE(side * side * 2, 8);
  const v = Buffer.alloc(n * n * 32),
    indices = Buffer.alloc(side * side * 24);
  let offset = 0;
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const i = y * n + x;
      [(2 * x) / side - 1, (2 * y) / side - 1, 0, 0, 0, 1, x / side, y / side].forEach((f, k) => {
        v.writeFloatLE(f, i * 32 + k * 4);
      });
      if (x < side && y < side)
        for (const j of [i, i + 1, i + n + 1, i, i + n + 1, i + n]) {
          indices.writeUInt32LE(j, offset);
          offset += 4;
        }
    }
  return Buffer.concat([Buffer.from('version 2.00\n'), header, v, indices]);
}
function draw(z, fidelity) {
  const item = `<Item class="MeshPart" referent="LOD"><Properties>
 <bool name="Anchored">true</bool><bool name="CanCollide">false</bool>
 <Content name="MeshId"><url>rbxasset://avatar/levels-test.mesh</url></Content>
 <token name="RenderFidelity">${fidelity}</token>
 <Vector3 name="size"><X>5</X><Y>5</Y><Z>1</Z></Vector3>
 <CoordinateFrame name="CFrame"><X>0</X><Y>3</Y><Z>${z}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
 </Properties></Item>`;
  writeFileSync(
    world,
    base.replace('<Item class="SpawnLocation"', item + '<Item class="SpawnLocation"'),
  );
  const r = spawnSync(process.execPath, ['run.mjs', 'play-paced-look-shot&steps=120'], {
    cwd: process.env.GRAPHICS_LAB || lab,
    encoding: 'utf8',
    maxBuffer: 1 << 26,
    env: {
      ...process.env,
      WORLD: world,
      ROBLOX_PACKAGES: packages,
      SHOT: join(temp, 'frame.png'),
      TIMEOUT: '90000',
    },
  });
  assert.equal(r.status, 0, r.stdout.slice(-500) + r.stderr.slice(-500));
  const report = JSON.parse(r.stdout.slice(r.stdout.indexOf('{')));
  assert.deepEqual(report.diagnostics || [], []);
  const stats = report.scene;
  console.log(z, fidelity, stats.slice(stats.lastIndexOf('parts ')));
  return ['mainTriangles', 'reducedSlots', 'lodSavedTriangles'].map((k) =>
    Number(stats.match(new RegExp(k + ' ([0-9]+)'))?.[1]),
  );
}
try {
  cpSync(
    process.env.ROBLOX_PACKAGES ||
      join(homedir(), 'Library/Application Support/Rook/content/packages'),
    packages,
    { recursive: true },
  );
  writeFileSync(join(packages, 'avatar/levels-test.mesh'), mesh());
  const near = draw(-20, 0),
    far = draw(-350, 0),
    precise = draw(-350, 1);
  assert.equal(far[1] - near[1], 1);
  assert.equal(far[2] - near[2], 2);
  assert.equal(precise[0] - far[0], 2);
  assert.deepEqual(near, precise);
  writeFileSync(join(packages, 'avatar/levels-test.mesh'), grid());
  const full = draw(-20, 0),
    medium = draw(-350, 0),
    low = draw(-700, 0),
    forced = draw(-700, 1);
  assert.deepEqual(full, forced);
  assert.equal(full[0] - near[0], 1152 - 4);
  assert.ok(medium[2] > 0 && low[2] > medium[2]);
  for (const frame of [medium, low]) {
    assert.equal(frame[0] + frame[2], full[0]);
    assert.equal(frame[1] - full[1], 1);
  }
} finally {
  rmSync(temp, { recursive: true, force: true });
}

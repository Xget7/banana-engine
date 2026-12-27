// Same static R6 mannequin with and without a streamed CharacterMesh.
// A matched pair of shadow settings also exercises the shadow-map path.
import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const lab = fileURLToPath(new URL('../../', import.meta.url));
const base = readFileSync(join(lab, 'baseplate.rbxlx'), 'utf8').replace(
  /<(bool|float) name="(GlobalShadows|PrioritizeLightingQuality|ShadowSoftness)">[^<]*<\/\1>\s*/g,
  '',
);
const out = mkdtempSync(join(tmpdir(), 'graphics-avatar-'));
console.log(out);
function render(name, packageMesh, softness) {
  const model = `<Item class="Model" referent="M"><Properties><string name="Name">Rig</string></Properties>
 <Item class="Humanoid" referent="H"><Properties><token name="RigType">0</token><bool name="RequiresNeck">false</bool></Properties></Item>
 <Item class="Part" referent="T"><Properties>
 <string name="Name">Torso</string><bool name="Anchored">true</bool>
 <Vector3 name="size"><X>4</X><Y>4</Y><Z>2</Z></Vector3>
 <CoordinateFrame name="CFrame"><X>5</X><Y>3</Y><Z>-2</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
 </Properties></Item>
 ${packageMesh ? '<Item class="CharacterMesh" referent="CM"><Properties><token name="BodyPart">1</token><Content name="MeshContent"><uri>rbxasset://avatar/meshes/torso.mesh</uri></Content></Properties></Item>' : ''}
 </Item>`;
  const sky = `Lighting</string><bool name="GlobalShadows">true</bool><bool name="PrioritizeLightingQuality">true</bool><float name="ShadowSoftness">${softness}</float>`;
  const world = join(out, name + '.rbxlx');
  writeFileSync(
    world,
    base
      .replace('<Item class="SpawnLocation"', model + '<Item class="SpawnLocation"')
      .replace('Lighting</string>', sky),
  );
  const r = spawnSync(process.execPath, ['run.mjs', 'play-paced-look-shot&steps=120'], {
    cwd: process.env.GRAPHICS_LAB || lab,
    encoding: 'utf8',
    maxBuffer: 1 << 26,
    env: { ...process.env, WORLD: world, SHOT: join(out, name + '.png'), TIMEOUT: '90000' },
  });
  assert.equal(r.status, 0, r.stdout.slice(-500) + r.stderr.slice(-500));
  const report = JSON.parse(r.stdout.slice(r.stdout.indexOf('{')));
  assert.deepEqual(report.diagnostics || [], []);
  const scene = report.scene;
  console.log(name, scene.slice(scene.lastIndexOf('parts ')));
  const value = (k) => Number(scene.match(new RegExp(k + ' ([0-9.]+)'))?.[1]);
  assert.ok(value('shadowTriangles') > 0);
  return {
    meshes: value('meshes'),
    triangles: value('mainTriangles'),
    softness: value('shadowSoftness'),
  };
}
const block = render('block', false, 0),
  hard = render('hard', true, 0),
  soft = render('soft', true, 1);
assert.ok(hard.meshes > block.meshes && hard.triangles > block.triangles);
assert.equal(hard.triangles, soft.triangles);
assert.equal(hard.softness, 0);
assert.equal(soft.softness, 1);

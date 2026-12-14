// Real web worker -> scene packet -> WebGPU, using local packages only
// for the particle images. No saved place or player content is modified.
import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const cwd = fileURLToPath(new URL('../../', import.meta.url));
const out = mkdtempSync(join(tmpdir(), 'graphics-vfx-'));
const world = join(out, 'effects.rbxlx');
const shot = join(out, 'effects.png');
const emitters = ['sparkles_main.dds', 'fire_main.dds']
  .map(
    (texture, i) => `
  <Item class="ParticleEmitter" referent="E${i}">
    <Properties>
      <string name="Name">Glow${i}</string>
      <Content name="Texture"><url>rbxasset://textures/particles/${texture}</url></Content>
      <float name="LightEmission">1</float>
      <float name="Rate">80</float>
      <ColorSequence name="Color">${i ? '0 1 0.35 0.08 0 1 1 0.08 0.02 0' : '0 0.1 0.6 1 0 1 0.3 1 1 0'} </ColorSequence>
      <NumberSequence name="Size">0 0.12 0 0.35 0.55 0 1 0 0 </NumberSequence>
      <NumberSequence name="Transparency">0 0.4 0 1 1 0 </NumberSequence>
      <NumberRange name="Speed">1 3 </NumberRange>
      <NumberRange name="Lifetime">1 2 </NumberRange>
    </Properties>
  </Item>`,
  )
  .join('');
const anchor = `<Item class="Part" referent="Anchor"><Properties>
  <bool name="Anchored">true</bool><bool name="CanCollide">false</bool>
  <float name="Transparency">1</float>
  <CoordinateFrame name="CFrame"><X>4</X><Y>3</Y><Z>-3</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
  </Properties>${emitters}
  <Item class="Attachment" referent="A0"><Properties/></Item>
  <Item class="Attachment" referent="A1"><Properties>
    <CoordinateFrame name="CFrame"><X>0</X><Y>-3</Y><Z>0</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
  </Properties></Item>
  <Item class="Beam" referent="Beam"><Properties>
    <Ref name="Attachment0">A0</Ref><Ref name="Attachment1">A1</Ref>
    <float name="Width0">0.1</float><float name="Width1">0.3</float>
    <bool name="FaceCamera">true</bool>
    <ColorSequence name="Color">0 1 0.4 0.1 0 1 0.1 0.7 1 0 </ColorSequence>
  </Properties></Item></Item>`;
const base = readFileSync(join(cwd, 'baseplate.rbxlx'), 'utf8');
writeFileSync(
  world,
  base
    .replace('<Item class="SpawnLocation"', anchor + '<Item class="SpawnLocation"')
    .replace(
      'Lighting</string></Properties>',
      'Lighting</string></Properties><Item class="BloomEffect" referent="Bloom"><Properties><bool name="Enabled">true</bool></Properties></Item>',
    ),
);
const run = spawnSync(process.execPath, ['run.mjs', 'play-paced-look-shot&steps=180'], {
  cwd,
  encoding: 'utf8',
  maxBuffer: 1 << 26,
  env: { ...process.env, WORLD: world, SHOT: shot, TIMEOUT: '90000' },
});
console.log('Fixture and capture', out);
assert.equal(run.status, 0, run.stdout.slice(-500) + run.stderr.slice(-500));
const report = JSON.parse(run.stdout.slice(run.stdout.indexOf('{')));
assert.deepEqual(report.diagnostics || [], []);
const scene = report.scene;
console.log(scene.slice(scene.lastIndexOf('parts ')));
assert.match(scene, /emitters 2\b/);
assert.match(scene, /bloom true/);
assert.match(scene, /beams 1\b/);
assert.ok(Number(scene.match(/particles (\d+)/)?.[1]) > 40);
assert.match(scene, /particleCalls 2\b/);

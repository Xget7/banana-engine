import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('../server/packages.mjs', import.meta.url));
const folders = [
  'avatar',
  'ExtraContent/LuaPackages',
  'ExtraContent/models',
  'ExtraContent/textures',
  'PlatformContent/pc/textures',
  'sounds',
  'textures',
];

test('a start without the client packages names what is missing', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'banana-packages-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const check = () => {
    const { status, stderr } = spawnSync(process.execPath, [script], {
      encoding: 'utf8',
      env: { ...process.env, ROBLOX_PACKAGES: root },
    });
    assert.equal(status, 0);
    return stderr;
  };
  mkdirSync(join(root, 'fonts'));
  mkdirSync(join(root, 'ExtraContent'));
  const said = check();
  assert(said.includes(root), said);
  for (const folder of folders) assert(said.includes(folder), folder);
  for (const folder of folders) {
    mkdirSync(join(root, folder), { recursive: true });
    if (folder !== 'sounds') writeFileSync(join(root, folder, 'file'), '');
  }
  assert.match(check(), /: sounds\n/);
  writeFileSync(join(root, 'sounds', 'file'), '');
  assert.equal(check(), '');
});

test('a missing package directory falls back to the installed Studio controls and content', (t) => {
  const home = mkdtempSync(join(tmpdir(), 'banana-studio-'));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const root = join(home, 'Applications/RobloxStudio.app/Contents/Resources');
  const assets = [
    'ExtraContent/models/DataModelPatch/DataModelPatch.rbxm',
    'PlatformContent/pc/textures/sky/sky512_up.tex',
    'avatar/characterR15DynamicHeadV2.rbxm',
  ];
  for (const name of assets) {
    const path = join(root, name.startsWith('avatar/') ? 'content' : '', name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, name);
  }
  writeFileSync(join(root, 'private'), 'hidden');
  const read = `
    import { packageFile, packageIndex } from ${JSON.stringify(script)};
    const files = packageIndex().map(([name]) => packageFile(name).toString()).sort();
    console.log(JSON.stringify([...files, packageFile("ExtraContent/models/../../private")]));
  `;
  const { status, stdout, stderr } = spawnSync(
    process.execPath,
    ['--input-type=module', '-e', read],
    {
      env: { ...process.env, HOME: home, ROBLOX_PACKAGES: join(home, 'missing') },
      encoding: 'utf8',
    },
  );
  assert.equal(status, 0, stderr);
  assert.deepEqual(JSON.parse(stdout), [...assets.sort(), null]);
});

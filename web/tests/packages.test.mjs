import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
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

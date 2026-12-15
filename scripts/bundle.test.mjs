import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';

const root = join(import.meta.dirname, '..');
const sha256 = (data) => createHash('sha256').update(data).digest('hex');

function fixture(t) {
  const out = join(root, 'out');
  mkdirSync(out, { recursive: true });
  const dir = mkdtempSync(join(out, 'bundle-test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const sim = join(dir, 'input');
  const bundle = join(dir, 'portable probe');
  mkdirSync(sim);
  writeFileSync(join(sim, 'browser.js'), 'throw Error("verification must not execute artifacts")');
  writeFileSync(join(sim, 'browser.wasm'), Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]));
  writeFileSync(join(sim, '.env'), 'PRIVATE');
  function cli(command, ...extra) {
    return spawnSync(
      process.execPath,
      [join(root, 'scripts/bundle.mjs'), command, bundle, ...extra],
      {
        cwd: dir,
        env: { ...process.env, SIM: sim },
        encoding: 'utf8',
      },
    );
  }
  const file = (name) => join(bundle, name);
  function create() {
    const result = cli('create');
    assert.equal(result.status, 0, result.stderr);
    const bytes = readFileSync(file('manifest.json'));
    assert.match(result.stdout, new RegExp(sha256(bytes)));
    return JSON.parse(bytes);
  }
  return { cli, file, sim, bundle, create };
}

test('the portable v1 manifest pins exactly the three payloads without disclosing host paths', (t) => {
  const { create, file, cli, sim } = fixture(t);
  const manifest = create();
  assert.equal(manifest.protocol, 'banana-probe-v1');
  assert.match(manifest.engineRevision, /^(?:[a-f0-9]{40}|[a-f0-9]{64})$/);
  assert.equal(typeof manifest.probeTracked, 'boolean');
  assert.equal(manifest.simulationSource, 'prebuilt');
  assert.equal(manifest.simulationRevision, null);
  assert(!JSON.stringify(manifest).includes(sim));
  assert(!existsSync(file('web/.env')));
  assert.deepEqual(Object.keys(manifest.files), [
    'engine/probe.mjs',
    'web/browser.js',
    'web/browser.wasm',
  ]);
  for (const [name, desc] of Object.entries(manifest.files)) {
    const bytes = readFileSync(file(name));
    assert.deepEqual(desc, { size: bytes.length, sha256: sha256(bytes) });
  }
  rmSync(sim, { recursive: true });
  const digest = sha256(readFileSync(file('manifest.json')));
  const verified = cli('verify', digest);
  assert.equal(verified.status, 0, verified.stderr);
  assert.match(verified.stdout, new RegExp(digest));
  assert.notEqual(cli('verify', '0'.repeat(64)).status, 0);
});

test('verification rejects incompatible protocols, modified payloads and unexpected files', (t) => {
  const { create, cli, file } = fixture(t);
  const manifest = create();
  const path = file('manifest.json');
  writeFileSync(path, JSON.stringify({ ...manifest, protocol: 'banana-probe-v2' }));
  assert.match(cli('verify').stderr, /protocol/i);
  writeFileSync(path, JSON.stringify(manifest));
  writeFileSync(file('web/.env'), 'PRIVATE');
  assert.notEqual(cli('verify').status, 0);
  rmSync(file('web/.env'));
  const js = file('web/browser.js');
  const original = readFileSync(js);
  writeFileSync(js, Buffer.alloc(original.length));
  assert.notEqual(cli('verify').status, 0);
  rmSync(js);
  assert.notEqual(cli('verify').status, 0);
});

test('creation rejects an existing destination, missing files and invalid WASM', (t) => {
  const { create, cli, file, sim, bundle } = fixture(t);
  create();
  const manifest = readFileSync(file('manifest.json'));
  assert.notEqual(cli('create').status, 0);
  assert.deepEqual(readFileSync(file('manifest.json')), manifest);
  rmSync(bundle, { recursive: true });
  writeFileSync(join(sim, 'browser.wasm'), 'not wasm');
  assert.notEqual(cli('create').status, 0);
  assert(!existsSync(bundle));
  rmSync(join(sim, 'browser.wasm'));
  assert.notEqual(cli('create').status, 0);
  assert(!existsSync(bundle));
});

test('linked inputs and linked output directories cannot stand in for bundled files', (t) => {
  const { create, cli, file, sim, bundle } = fixture(t);
  create();
  rmSync(join(sim, '.env'));
  rmSync(file('web'), { recursive: true });
  symlinkSync(sim, file('web'), 'dir');
  assert.notEqual(cli('verify').status, 0);
  rmSync(bundle, { recursive: true });
  rmSync(join(sim, 'browser.js'));
  symlinkSync(join(sim, 'browser.wasm'), join(sim, 'browser.js'));
  assert.notEqual(cli('create').status, 0);
  assert(!existsSync(bundle));
});

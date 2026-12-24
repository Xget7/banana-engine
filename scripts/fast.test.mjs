import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { environment, plan } from './fast.mjs';

const crate = 'engine/rook/crates/rook-sample/';

function fixture(t) {
  const dir = mkdtempSync(join(tmpdir(), 'fast-test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const tested = '#[test]\nfn works() {}\n';
  for (const [path, text] of Object.entries({
    'Cargo.toml': '',
    'src/lib.rs': '',
    'src/tests.rs': tested,
    'src/fluid.rs': tested,
    'src/explosion.rs': '',
    'src/joints.rs': '',
    'src/joints/drives.rs': '',
    'src/api/methods/navigation.rs': '',
    'src/tests/joints.rs': tested,
    'src/tests/navigation/paths.rs': tested,
    'src/tests/scripting/navigation.rs': tested,
    'src/tests/support.rs': '',
    'tests/leftovers.rs': tested,
  })) {
    const file = join(dir, crate, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  return (...paths) => plan(paths, { dir });
}

const base = 'cargo test --locked -p rook-sample';
const lines = ({ commands }) => commands.map((command) => command.join(' '));

test('a module runs its own tests or the tests of its topic', (t) => {
  const select = fixture(t);
  for (const [path, filters] of [
    ['src/fluid.rs', 'fluid::'],
    ['src/joints/drives.rs', 'tests::joints::'],
    ['src/tests/joints.rs', 'tests::joints::'],
    ['src/api/methods/navigation.rs', 'tests::navigation:: tests::scripting::navigation::'],
  ])
    assert.deepEqual(lines(select(crate + path)), [`${base} --lib -- ${filters}`]);
});

test('a change without a matching topic runs the whole crate', (t) => {
  const select = fixture(t);
  for (const path of [
    'src/lib.rs',
    'src/tests.rs',
    'src/tests/support.rs',
    'src/explosion.rs',
    'src/deleted.rs',
    'Cargo.toml',
  ])
    assert.deepEqual(lines(select(crate + path, `${crate}src/fluid.rs`)), [`${base} --lib`]);
});

test('an integration test runs alone', (t) => {
  assert.deepEqual(lines(fixture(t)(`${crate}tests/leftovers.rs`)), [`${base} --test leftovers`]);
});

test('paths without a fast test are reported', (t) => {
  const select = fixture(t);
  assert.deepEqual(select('player/start.js').skipped, ['player/start.js']);
  assert.equal(select('web/browser.rs').simulation, true);
  assert.equal(select(`${crate}src/fluid.rs`).simulation, false);
});

test('an inherited setting cannot turn incremental compilation off', () => {
  assert.deepEqual(environment({ CARGO_INCREMENTAL: '0', HOME: '/home' }), { HOME: '/home' });
});

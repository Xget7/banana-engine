import assert from 'node:assert/strict';
import test from 'node:test';
import { inspect, loadSources } from './architecture.mjs';
import { cargoIssues } from './cargo.mjs';
import { checkScope, owner, source } from './files.mjs';
import { allowed, imports } from './layers.mjs';

test('only the engine and editor own runtime source in this repository', () => {
  for (const file of ['engine/probe.mjs', 'engine/rook/Cargo.toml', 'web/worker.js']) {
    assert.equal(owner(file), 'engine', file);
  }
  assert.equal(owner('player/addon.mjs'), 'editor');
  assert.equal(owner('scripts/quality/run.mjs'), undefined);
  assert.equal(owner('control/proxy.mjs'), undefined);
  assert(source('engine/probe.mjs'));
  assert(!source('engine/rook/Cargo.toml'));
  assert(!allowed('web/play.js', 'control/proxy.mjs'));
  assert(!allowed('player/addon.mjs', 'control/proxy.mjs'));
});

test('scoped checks accept only declared imports from the other scope', () => {
  for (const scope of ['engine', 'editor']) {
    assert.equal(checkScope(['--scope=' + scope]), scope);
  }
  assert.throws(() => checkScope(['--scope=harness']), /Unknown check scope/);
  const editor = new Map([['player/tests/planner.mjs', "import '../../web/tab.mjs'"]]);
  assert.deepEqual(inspect(editor, 'editor'), []);
  assert.match(inspect(editor).join(' '), /missing module/);
  editor.set('player/addon.mjs', "import '../web/tab.mjs'");
  assert.match(inspect(editor, 'editor').join(' '), /missing module/);
});

test('the editor loads an optional host adapter at one declared entry point', () => {
  const adapter = 'player/server/control.mjs';
  const addon = 'player/addon.mjs';
  assert.deepEqual(
    inspect(
      new Map([
        [addon, "import {loadControl} from './server/control.mjs'"],
        [adapter, 'await import(url.href)'],
        ['player/tests/control.test.mjs', "import '../addon.mjs'; import '../server/control.mjs'"],
      ]),
    ),
    [],
  );
  for (const [file, text] of [
    [addon, "import '../control/proxy.mjs'"],
    [addon, "import(process.env.CITY_CONTROL || new URL('../control/proxy.mjs', import.meta.url))"],
    [adapter, "import 'banana-harness/control/proxy.mjs'"],
    [adapter, "import '../../control/proxy.mjs'"],
    [adapter, 'import(config.name)'],
    ['player/server/world.mjs', 'import(url.href)'],
    ['engine/probe.mjs', 'import(url.href)'],
    ['web/run.mjs', "import '../../banana-harness/wasm/workshop/behavior.mjs'"],
  ]) {
    assert.match(
      inspect(new Map([[file, text]])).join(' '),
      /cannot import|missing module|dynamic module/,
      text,
    );
  }
});

test('filesystem reads cannot bypass the engine and editor interfaces', () => {
  for (const [file, text] of [
    ['player/addon.mjs', "new URL('../control/proxy.mjs', import.meta.url)"],
    ['player/server/control.mjs', "path.join(root, 'control', 'proxy.mjs')"],
    ['engine/probe.mjs', "new URL('../../another-repo/entry.mjs', import.meta.url)"],
    ['web/server/addon.mjs', "readFileSync('../../crates/kernel/src/lib.rs')"],
    ['web/browser.rs', 'const DATA: &str = include_str!(r#"../control/proxy.mjs"#);'],
    ['web/browser.rs', 'const DATA: &[u8] = include_bytes!("../../banana-harness/assets/data");'],
    ['web/run.mjs', "readFileSync('../player/server/control.mjs')"],
  ]) {
    assert.match(inspect(new Map([[file, text]])).join(' '), /cannot load/, text);
  }
  assert.deepEqual(
    inspect(
      new Map([
        ['engine/probe.mjs', "new URL('../web/' + name, import.meta.url)"],
        ['player/tests/planner.mjs', "new URL('../../web/browser.js', import.meta.url)"],
        ['player/server/world.mjs', "new URL('../../fixtures/clearview.rbxl', import.meta.url)"],
        ['web/draw/src/lib.rs', 'include!("../../host.rs")'],
        ['web/browser.rs', 'let key = "control";'],
      ]),
    ),
    [],
  );
});

test('Cargo path dependencies stay local and point from the editor to the engine', () => {
  const dependency = (file, path) =>
    cargoIssues([{ manifest_path: file, dependencies: [{ path }] }]);
  for (const [from, to] of [
    ['web/host/Cargo.toml', 'crates/kernel'],
    ['engine/rook/Cargo.toml', 'player/model-inspect'],
    ['player/model-inspect/Cargo.toml', 'crates/kernel'],
    ['web/draw/Cargo.toml', '../other/engine/rook'],
    ['player/model-inspect/Cargo.toml', '../banana-harness/crates/kernel'],
  ]) {
    assert.equal(dependency(from, to).length, 1, from);
  }
  assert.deepEqual(
    dependency('player/model-inspect/Cargo.toml', 'engine/rook/crates/rook-dom'),
    [],
  );
  assert.deepEqual(dependency('web/draw/Cargo.toml', 'engine/rook/crates/rook-render'), []);
});

test('only the direct imports in the domain diagram are allowed', () => {
  const edges = new Set(
    'config:types repo:config service:repo service:providers runtime:service ui:runtime app:providers app:runtime providers:utils'.split(
      ' ',
    ),
  );
  const path = (role) => 'player/quests/' + role + '.js';
  assert.equal(Object.keys(imports).length, 9);
  for (const from of Object.keys(imports))
    for (const to of Object.keys(imports)) {
      const pair = from + ':' + to;
      assert.equal(allowed(path(from), path(to)), edges.has(pair), pair);
    }
  assert(!allowed(path('service'), 'player/other/repo.js'));
  assert(!allowed(path('service'), 'web/quests/repo.js'));
  assert(!allowed('web/play.js', 'web/server/relay.mjs'));
  assert(!allowed('player/planner.js', 'player/tests/planner.mjs'));
  assert(allowed('player/addon.mjs', 'player/server/control.mjs'));
});
test('imports, re-exports, workers, scripts and computed loads cannot skip layers', () => {
  for (const text of [
    "import './repo.js'",
    "export {x} from './repo.js'",
    "import('./repo.js')",
    "require('./repo.js')",
    "new Worker('repo.js')",
    "importScripts('service.js','repo.js')",
    'import(name)',
    "import 'node:fs'",
    "import '../quests/../quests/repo.js?tag=2'",
  ]) {
    const errors = inspect(
      new Map([
        ['player/quests/runtime.js', text],
        ['player/quests/service.js', ''],
        ['player/quests/repo.js', ''],
      ]),
    );
    assert.equal(errors.length, 1, text);
    assert.match(errors[0], /cannot import|dynamic module/);
  }
  const messages = inspect(
    new Map([
      ['web/index.html', '<script src="./sound.js"></script>'],
      ['web/sound.js', ''],
      ['player/misc.js', ''],
      ['player/quests/ui.ts', "import type {X} from './missing'"],
    ]),
  );
  assert.match(messages.join('\n'), /app cannot import web\/sound/);
  assert.match(messages.join('\n'), /unclassified module/);
  assert.match(messages.join('\n'), /missing module/);
});
test('all current modules have a valid dependency direction', () => {
  assert.deepEqual(inspect(loadSources()), []);
});

test('a mounted add-on can use sibling files and the tab API, while missing files fail', () => {
  const sources = new Map([
    ['web/render-lab/replay.js', "import './draw.js';import './perf.js';import('./passes.js');"],
    ['web/render-lab/passes.js', ''],
    ['web/perf.js', ''],
  ]);
  assert.deepEqual(inspect(sources), []);
  sources.delete('web/render-lab/passes.js');
  assert.match(inspect(sources).join(' '), /missing module/);
});

test('tab and editor servers cannot import browser implementations through legal layers', () => {
  const sources = new Map([
    ['web/run.mjs', "import './worker.js'"],
    ['web/worker.js', ''],
    ['player/addon.mjs', "import './ticket-model.js'"],
    ['player/ticket-model.js', ''],
  ]);
  assert.deepEqual(inspect(sources), [
    'web/run.mjs:1 app cannot import web/worker.js (runtime)',
    'player/addon.mjs:1 app cannot import player/ticket-model.js (runtime)',
  ]);
  assert(allowed('web/run.mjs', 'web/server/relay.mjs'));
  assert(allowed('player/tests/planner.mjs', 'player/ticket-model.js'));
});

test('only the packer shares the worker pack contract across runtimes', () => {
  assert(allowed('web/server/world-packs.mjs', 'web/pack-client.js'));
  assert(!allowed('web/server/relay.mjs', 'web/pack-client.js'));
  assert(!allowed('web/server/world-packs.mjs', 'web/decode-pool.js'));
});

test('only the photo booth drives the test browser outside the tests', () => {
  assert(allowed('web/photos/photograph.mjs', 'web/photos/addon.mjs'));
  assert(allowed('web/photos/booth.mjs', 'web/tab.mjs'));
  assert(!allowed('web/photos/photograph.mjs', 'web/tab.mjs'));
  assert(!allowed('web/run.mjs', 'web/tab.mjs'));
});

test('only the bundled editor view imports the React browser modules', () => {
  const view = 'player/interview/ui.jsx';
  const react =
    "import 'react'; import 'react-dom'; import 'react-dom/client'; import 'motion/react'";
  assert.deepEqual(inspect(new Map([[view, react]])), []);
  for (const [file, text] of [
    [view, "import 'node:fs'"],
    [view, "import 'react-dom/server'"],
    ['player/planner.js', react],
    ['web/play.js', react],
  ]) {
    assert.match(inspect(new Map([[file, text]])).join(' '), /cannot import/);
  }
});

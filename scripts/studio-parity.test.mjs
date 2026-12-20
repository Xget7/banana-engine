import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('./studio-parity.mjs', import.meta.url));

test('requires two complete captures and propagates mismatches from the runner', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'studio-parity-test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const runner = join(dir, 'fake-xtask');
  writeFileSync(
    runner,
    `#!/bin/sh
case "$4" in
  record)
    mkdir -p "$3/expected/tween"
    printf '%s\\n' '-- studio 0.751.0.7511587' '-- signals: deferred' 'scalar 1' > "$3/expected/tween/smooth_damp.txt"
    ;;
  run)
    if [ -n "$FAKE_MISMATCH" ]; then
      printf 'FAIL tween/smooth_damp\\n     - scalar 1\\n     + scalar 2\\n'
      exit 1
    fi
    printf '1 passed, 0 failed, 0 without expectations\\n'
    ;;
esac
`,
    { mode: 0o700 },
  );
  const first = join(dir, 'first');
  const repeat = join(dir, 'repeat');
  const run = (args, env = process.env) =>
    spawnSync(process.execPath, [script, ...args], { encoding: 'utf8', env });
  const capture = (path) => run(['capture', path, runner, 'DisposableTest', 'tween/smooth_damp']);
  const compare = () => ['compare', first, runner, repeat];
  assert.equal(capture(first).status, 0);
  assert.equal(run(compare()).status, 1);
  assert.equal(capture(repeat).status, 0);
  assert.equal(run(compare()).status, 0);
  rmSync(join(first, 'banana'), { recursive: true });
  const mismatch = run(compare(), { ...process.env, FAKE_MISMATCH: '1' });
  assert.equal(mismatch.status, 1);
  assert.match(mismatch.stderr, /run exited 1/);
  rmSync(join(repeat, 'expected'), { recursive: true });
  assert.equal(run(compare()).status, 1);
});

test('local play import rejects absent or duplicated context observations', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'studio-parity-import-test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const place = join(dir, 'capture');
  const logfile = join(dir, 'mock-studio.log');
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });
  const prepare = run('prepare', place, 'tween/smooth_damp', 'gui/text');
  assert.equal(prepare.status, 0, prepare.stderr);
  const { marker, cases } = JSON.parse(readFileSync(join(place, 'play.json')));
  const row = ({ id, context }) =>
    `[FLog::CreatorOutput] ${marker} ${JSON.stringify({
      id,
      context,
      version: '0.751.0.7511598',
      signals: 'immediate',
      ok: true,
      lines: ['synthetic importer test row'],
    })}\n`;
  writeFileSync(logfile, row(cases[0]));
  assert.equal(run('ingest', place, logfile).status, 1);
  writeFileSync(logfile, row(cases[0]) + row(cases[0]));
  assert.equal(run('ingest', place, logfile).status, 1);
  writeFileSync(logfile, cases.map(row).join(''));
  const ingested = run('ingest', place, logfile);
  assert.equal(ingested.status, 0, ingested.stderr);
});

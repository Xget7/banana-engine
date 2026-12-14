// The command line's sync with Roblox (roblox.mjs), run as a person runs it, with Open Cloud played by the
// stand-in (roblox-standin.preload.mjs): place 777 in universe 55 is the lab's baseplate.
// `inspect` and `compare` open the tab's engine in headless Chrome.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const lab = fileURLToPath(new URL('../', import.meta.url));
const baseplate = readFileSync(join(lab, 'baseplate.rbxlx'));
const folder = mkdtempSync(join(tmpdir(), 'roblox-cli-'));
after(() => rmSync(folder, { recursive: true, force: true }));
// A key a person has in their shell stays out of the tests.
const clean = Object.fromEntries(
  Object.entries(process.env).filter(([name]) => !name.startsWith('ROBLOX_')),
);
const signed = {
  ROBLOX_OPEN_CLOUD_API_KEY: 'test-key',
  ROBLOX_PLACE_ID: '777',
  ROBLOX_UNIVERSE_ID: '55',
};

/** One run of the command line: how it ended, what it said, and what it asked of Open Cloud. */
function cli(args, env = signed) {
  return new Promise((done, failed) => {
    const child = spawn(
      process.execPath,
      ['--import', './tests/roblox-standin.preload.mjs', 'roblox.mjs', ...args],
      { cwd: lab, env: { ...clean, ...env } },
    );
    let out = '',
      err = '';
    child.stdout.on('data', (text) => (out += text));
    child.stderr.on('data', (text) => (err += text));
    child.once('error', failed);
    child.once('close', (code) => {
      const lines = err.split('\n'),
        asked = lines
          .filter((line) => line.startsWith('[stand-in] '))
          .map((line) => JSON.parse(line.slice(11)));
      done({
        code,
        out,
        err: lines.filter((line) => !line.startsWith('[stand-in] ')).join('\n'),
        asked,
      });
    });
  });
}
const changes = (asked) =>
  asked.filter(
    ({ method, path }) => method !== 'GET' && !path.endsWith('/luau-execution-session-tasks'),
  );

test('without a key or a place nothing is asked of Roblox, and the missing setting is named', async () => {
  const noKey = await cli(['check'], { ROBLOX_PLACE_ID: '777' });
  assert.equal(noKey.code, 2);
  assert.match(noKey.err, /ROBLOX_OPEN_CLOUD_API_KEY/);
  assert.deepEqual(noKey.asked, []);
  const noPlace = await cli(['save', join(lab, 'baseplate.rbxlx'), '--yes'], {
    ROBLOX_OPEN_CLOUD_API_KEY: 'test-key',
  });
  assert.equal(noPlace.code, 2);
  assert.match(noPlace.err, /ROBLOX_PLACE_ID/);
  assert.deepEqual(noPlace.asked, []);
});

test('check pulls the place and runs a line there, and changes nothing', async () => {
  const { code, out, asked } = await cli(['check']);
  assert.equal(code, 0, out);
  assert.match(out, /pull +ok: [\d,]+ bytes, rbxlx/);
  assert.match(out, /run +ok: a script ran in place 777, version 1/);
  assert.match(out, /save +not tried/);
  assert.deepEqual(changes(asked), []);
  assert.ok(!out.includes('test-key'));
});

test('check says what a key lacks and ends in failure', async () => {
  const { code, out } = await cli(['check'], {
    ...signed,
    ROBLOX_OPEN_CLOUD_API_KEY: 'another-key',
  });
  assert.equal(code, 1);
  assert.match(out, /pull +failed: Roblox answered HTTP 401: Invalid API Key/);
  assert.match(out, /run +failed: Roblox answered HTTP 401/);
  assert.ok(!out.includes('another-key'));
});

test('pull writes the place file Roblox has', async () => {
  const to = join(folder, 'pulled.rbxlx');
  const { code, out, asked } = await cli(['pull', '777', to]);
  assert.equal(code, 0);
  assert.deepEqual(readFileSync(to), baseplate);
  assert.match(out, /Place 777: [\d,]+ bytes, rbxlx/);
  assert.equal(asked[0].path, '/asset-delivery-api/v1/assetId/777');
  // The file itself comes from the CDN, without the key.
  assert.equal(asked[1].keyed, false);
});

test('a save sends nothing until it is told --yes', async () => {
  const asking = await cli(['save', join(lab, 'baseplate.rbxlx')]);
  assert.equal(asking.code, 2);
  assert.match(asking.err, /This would send .* Roblox place 777, saved and not published/);
  assert.match(asking.err, /Nothing was sent/);
  assert.deepEqual(asking.asked, []);
  const publishing = await cli(['save', join(lab, 'baseplate.rbxlx'), '--publish']);
  assert.match(publishing.err, /PUBLISHED/);
  assert.deepEqual(publishing.asked, []);
});

test('a save sends the file to the configured place: saved, published, or by the older route', async () => {
  const path = join(lab, 'baseplate.rbxlx');
  const saved = await cli(['save', path, '--yes']);
  assert.equal(saved.code, 0, saved.err);
  assert.match(saved.out, /Place 777 is at version 2 on Roblox, saved and not published\./);
  const [sent] = changes(saved.asked);
  assert.deepEqual(
    [sent.method, sent.path, sent.request],
    ['PATCH', '/assets/v1/assets/777', { assetId: 777, assetType: 'Place', published: false }],
  );
  const published = await cli(['save', path, '--yes', '--publish']);
  assert.match(published.out, /version 2 on Roblox, published\./);
  assert.equal(changes(published.asked)[0].request.published, true);
  const older = await cli(['save', path, '--yes', '--via', 'versions']);
  assert.match(older.out, /version 2 on Roblox, saved and not published\./);
  assert.deepEqual(
    [changes(older.asked)[0].method, changes(older.asked)[0].path],
    ['POST', '/universes/v1/55/places/777/versions'],
  );
});

test('a save refuses what is no place file and a flag it does not know', async () => {
  const other = join(folder, 'notes.txt');
  writeFileSync(other, 'not a place');
  const notPlace = await cli(['save', other, '--yes']);
  assert.equal(notPlace.code, 2);
  assert.match(notPlace.err, /is not a place file/);
  assert.deepEqual(notPlace.asked, []);
  const mistyped = await cli(['save', join(lab, 'baseplate.rbxlx'), '--yes', '--publsh']);
  assert.equal(mistyped.code, 2);
  assert.match(mistyped.err, /save has no --publsh/);
  assert.deepEqual(mistyped.asked, []);
});

test('a word that looks like a flag, or one too many, stops a command before anything is asked', async () => {
  const path = join(lab, 'baseplate.rbxlx');
  for (const args of [
    ['pull', '777', '-version', '5'],
    ['pull', '777', join(folder, 'a.rbxlx'), 'extra'],
    ['save', path, 'another.rbxl', '--yes'],
    ['save', path, '-publish', '--yes'],
    ['check', '777'],
    ['compare', 'census.luau', '-version', '1'],
  ]) {
    const { code, err, asked } = await cli(args);
    assert.equal(code, 2, args.join(' ') + ': ' + err);
    assert.match(err, /has no -|takes (no|at most|one)/, args.join(' '));
    assert.deepEqual(asked, [], args.join(' '));
  }
});

test('run shows what a script returned and printed, and fails when the script does', async () => {
  const script = join(folder, 'script.luau');
  writeFileSync(script, 'print("one") return 1, "two"');
  const answer = join(folder, 'answer.json');
  writeFileSync(answer, JSON.stringify({ results: [1, 'two'], logs: ['one', 'two', 'three'] }));
  const ran = await cli(['run', script], { ...signed, STANDIN_LUAU: answer });
  assert.equal(ran.code, 0, ran.err);
  assert.match(ran.out, /COMPLETE in place 777, version 1/);
  assert.match(ran.out, /\| one\n {2}\| two\n {2}\| three/);
  assert.deepEqual(JSON.parse(ran.out.slice(ran.out.indexOf('['))), [1, 'two']);
  writeFileSync(
    answer,
    JSON.stringify({
      error: { code: 'SCRIPT_ERROR', message: 'script.luau:1: boom' },
      logs: ['before'],
    }),
  );
  const broke = await cli(['run', script], { ...signed, STANDIN_LUAU: answer });
  assert.equal(broke.code, 1);
  assert.match(broke.out, /FAILED/);
  assert.match(broke.err, /SCRIPT_ERROR: script\.luau:1: boom/);
});

let census;
test('inspect asks the tab about a place file, without a key', async () => {
  const { code, out, err, asked } = await cli(['inspect', join(lab, 'baseplate.rbxlx')], {});
  assert.equal(code, 0, err);
  census = out.trimEnd().split('\n');
  assert.ok(
    census.includes(
      'Workspace.Baseplate [Part] size 512,8,512 at 0,-4,0 looks 0,0,-1 up 0,1,0 color 97,97,97 Plastic anchored true collide true transparency 0',
    ),
    out,
  );
  assert.ok(
    census.includes(
      'Workspace.SpawnLocation [SpawnLocation] size 4,1,4 at 0,0.5,0 looks 0,0,-1 up 0,1,0 color 163,162,165 Plastic anchored true collide true transparency 0',
    ),
  );
  assert.match(err, /\d+ lines from census\.luau/);
  assert.deepEqual(asked, []);
});

test('inspect says why a probe stopped in the tab', async () => {
  const probe = join(folder, 'broken.luau');
  writeFileSync(probe, 'error("no such thing")');
  const { code, err } = await cli(['inspect', join(lab, 'baseplate.rbxlx'), probe], {});
  assert.equal(code, 1);
  assert.match(err, /The probe stopped in the tab: .*no such thing/);
});

test('compare holds the tab against Roblox on the version Roblox ran, and reports each line only one says', async () => {
  assert.ok(census, 'inspect ran first');
  const answer = join(folder, 'census.json'),
    out = join(folder, 'compare');
  // A Roblox that says what the tab says.
  writeFileSync(answer, JSON.stringify({ results: [census] }));
  const agreed = await cli(['compare', '--out', out, '--at-least', '100'], {
    ...signed,
    STANDIN_LUAU: answer,
  });
  assert.equal(agreed.code, 0, agreed.err + agreed.out);
  assert.match(
    agreed.out,
    new RegExp(
      `Roblox says ${census.length} lines and the tab ${census.length}: ${census.length} are the same, 100\\.0 %`,
    ),
  );
  // The file the tab was given is the version the task ran in, pulled by its number.
  assert.ok(
    agreed.asked.some(({ path }) => path === '/asset-delivery-api/v1/assetId/777/version/1'),
  );
  assert.deepEqual(readFileSync(join(out, 'place-777-v1.rbxlx')), baseplate);
  assert.deepEqual(changes(agreed.asked), []);
  // A Roblox with a part where the tab has it elsewhere, and a service the tab doesn't have.
  const part = census.findIndex((line) => line.startsWith('Workspace.Baseplate [Part]'));
  const theirs = census
    .with(part, census[part].replace('at 0,-4,0', 'at 0,-10,0'))
    .concat('MaterialService [MaterialService]');
  writeFileSync(answer, JSON.stringify({ results: [theirs] }));
  const differed = await cli(['compare', '--out', out, '--at-least', '99'], {
    ...signed,
    STANDIN_LUAU: answer,
  });
  assert.equal(differed.code, 1);
  assert.match(
    differed.out,
    /Only Roblox says \(2\):\n {2}MaterialService \[MaterialService\]\n {2}Workspace\.Baseplate \[Part\] .* at 0,-10,0 /,
  );
  assert.match(
    differed.out,
    /Only the tab says \(1\):\n {2}Workspace\.Baseplate \[Part\] .* at 0,-4,0 /,
  );
  assert.match(differed.err, /Under the 99 % asked for/);
  const report = JSON.parse(readFileSync(join(out, 'place-777-v1-census.json'), 'utf8'));
  assert.deepEqual(
    [report.version, report.same, report.roblox.lines, report.tab.lines],
    [1, census.length - 1, census.length + 1, census.length],
  );
  assert.equal(report.agreement, (census.length - 1) / (census.length + 2));
  assert.deepEqual(report.onlyTab, [census[part]]);
  assert.deepEqual(readdirSync(out).sort(), ['place-777-v1-census.json', 'place-777-v1.rbxlx']);
});

test('compare refuses a script that is no probe', async () => {
  const answer = join(folder, 'number.json');
  writeFileSync(answer, JSON.stringify({ results: [42] }));
  const { code, err } = await cli(['compare', '--out', join(folder, 'none')], {
    ...signed,
    STANDIN_LUAU: answer,
  });
  assert.equal(code, 1);
  assert.match(err, /census\.luau is no probe: on Roblox it did not return a list of strings/);
});

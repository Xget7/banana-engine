import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { audit, saveAudit } from './audit.mjs';

test('direct JSON shape guesses surface at the decoder line', () => {
  const source = [
    'const {x} = JSON.parse(raw);',
    'for (const id of await response.json()) use(id);',
    'const scale = JSON.parse(raw)[key];',
    'const next = {...JSON.parse(raw)};',
    'const data = (await response.json()).data;',
    'const asserted = JSON.parse(raw) as Record<string, string>;',
    'const [item] = JSON.parse(raw);',
  ];
  const { findings, grades } = audit(new Map([['player/quests/service.ts', source.join('\n')]]));
  assert.deepEqual(
    findings.map((f) => [f.rule, f.line]),
    source.map((_, i) => ['boundary', i + 1]),
  );
  assert.equal(grades.player.letter, 'D');
});

test('passes explicit decoders, unknown, unrelated member access, fixtures and strings', () => {
  const { findings } = audit(
    new Map([
      [
        'player/quests/repo.js',
        `
     const value = validate(JSON.parse(raw));
     const ids = decode(await response.json());
     const text = 'JSON.parse(input).x';
     const data = byKey[JSON.parse(raw)];
     res.json(body).end();
    `,
      ],
      ['player/quests/service.ts', 'const candidate=JSON.parse(raw) as unknown;'],
      ['player/tests/reader.mjs', 'const value = JSON.parse(payload).x;'],
    ]),
  );
  assert.deepEqual(findings, []);
});

test('shared policy candidates survive parameter renames and formatting, keeping literals distinct', () => {
  const first = 'web/server/opencloud.mjs';
  const second = 'web/server/relay.mjs';
  const sources = new Map([
    [
      second,
      `const valid = host => /(^|\\.)example\\.org$/.test( host );
              const another = host => /(^|\\.)example\\.net$/.test( host );`,
    ],
    [first, 'const allowed = (name) => /(^|\\.)example\\.org$/.test(name);'],
  ]);
  const result = audit(sources);
  assert.deepEqual(result, audit(new Map([...sources].reverse())));
  assert.equal(result.findings.length, 1);
  const [clone] = result.findings;
  assert.equal(clone.rule, 'duplicate');
  assert.equal(clone.file, second);
  assert.ok(clone.detail.includes(first));
  assert.equal(result.grades.web.letter, 'B');
});

test('one forbidden edge takes priority and leaves other grades independent', () => {
  const { grades, findings } = audit(
    new Map([
      ['player/quests/types.js', "import './service.js';"],
      ['player/quests/service.js', ''],
      ['web/worker.js', 'JSON.parse(payload).x; JSON.parse(raw).y;'],
      ['engine/probe.mjs', 'const protocol = 1;'],
    ]),
  );
  assert.equal(findings[0].rule, 'architecture');
  assert.equal(grades.player.letter, 'F');
  assert.equal(grades.web.letter, 'C');
  assert.equal(grades.engine.letter, 'A');
});

test('successive reports record changes and preserve invalid history', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'quality-'));
  t.after(() => rmSync(dir, { force: true, recursive: true }));
  const path = join(dir, 'nested', 'grades.json');
  const save = (text) => saveAudit(new Map([['player/planner.js', text]]), path);
  assert.equal(save('').grades.player.delta, null);
  assert.equal(save('JSON.parse(data).y').grades.player.delta, 1);
  assert.equal(save('JSON.parse(data).y').grades.player.delta, 0);
  const result = save('validate(JSON.parse(data))');
  assert.equal(result.grades.player.delta, -1);
  assert.deepEqual(JSON.parse(readFileSync(path, 'utf8')), result);
  const corrupt = '{"grades":{"player":{"count":"1"}}}';
  writeFileSync(path, corrupt);
  assert.throws(() => save(''), /Invalid grade history/);
  assert.equal(readFileSync(path, 'utf8'), corrupt);
});

test('handling a rejected JSON promise is separate from inspecting a result', () => {
  const result = audit(
    new Map([
      [
        'web/worker.js',
        'const body=await r.json().catch(()=>null); const item=(await r.json()).name;',
      ],
    ]),
  );
  assert.equal(result.findings.length, 1);
});

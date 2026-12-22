import assert from 'node:assert/strict';
import test from 'node:test';
import { initialBoard, key } from '../quests/config.js';
import { mergeTickets } from '../quests/service.js';
import { board } from '../quests/types.js';
import { connectBoard, filterTickets, queuedTicket } from '../ticket-model.js';

const task = (id, fields) => ({
  id,
  title: 'Check the bridge',
  description: '',
  owner: 'Unassigned',
  tag: 'World',
  status: 0,
  priority: 1,
  comments: [],
  checks: [],
  ...fields,
});

function storage(t) {
  const data = new Map();
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      getItem: (k) => data.get(k) ?? null,
      setItem: (k, v) => data.set(k, v),
    },
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'localStorage', previous);
    else Reflect.deleteProperty(globalThis, 'localStorage');
  });
  return data;
}

test('a new board has no tasks until the creator adds one or a robot queues work', () => {
  assert.deepEqual(initialBoard(), { tickets: [], next: 1 });
  assert.deepEqual(mergeTickets(initialBoard(), []), []);
  const queued = queuedTicket(
    { role: 'sfx', label: 'SFX Specialist', goal: 'Chime', reason: 'specialist_unavailable' },
    0,
  );
  const mine = task('CV-1');
  assert.deepEqual(
    mergeTickets({ tickets: [mine], next: 2 }, [queued]).map(({ id }) => id),
    ['NEXT-sfx-1', 'CV-1'],
  );
});

test('invalid persisted records cannot reach the search or details', () => {
  for (const invalid of [
    null,
    { checks: [null] },
    { comments: [1] },
    { title: null },
    { priority: 4 },
    { status: -1 },
    { jobId: 1 },
  ]) {
    const row = invalid === null ? null : task('CV-1', invalid);
    assert.throws(() => board({ tickets: [row], next: 2 }), /Invalid quest board/);
  }
  assert.throws(
    () => board({ tickets: [task('CV-1'), task('CV-1')], next: 2 }),
    /Invalid quest board/,
  );
});

test('a creator task round-trips and the last usable board survives a broken storage update', (t) => {
  const data = storage(t);
  const warnings = [];
  const model = connectBoard((message) => warnings.push(message));
  const value = model.load();
  value.tickets.push(task('CV-1', { owner: 'You', comments: ['Review at dusk'] }));
  value.next = 2;
  assert(model.save());
  const saved = model.load();
  assert.deepEqual(saved, value);
  assert.equal(filterTickets(model.tickets(), { query: 'dusk' })[0].owner, 'You');
  data.set(key, '{"tickets":[null],"next":2}');
  assert.equal(model.load(), saved);
  assert.equal(warnings.length, 1);
  assert.match(data.get(key), /null/);
});

test('a board saved with samples keeps only what the creator wrote or worked on', () => {
  const saved = {
    next: 26,
    showExamples: true,
    tickets: [
      task('CV-25', { kind: '', title: 'Dig a canal', owner: 'Retired' }),
      task('CV-24', { kind: 'tree', example: true }),
      task('CV-23', { kind: 'bench', example: true, comments: ['Near the path'] }),
      task('CV-19', { kind: 'lights', example: true, owner: 'You', status: 3 }),
    ],
  };
  assert.deepEqual(board(saved), {
    next: 26,
    tickets: [
      task('CV-25', { title: 'Dig a canal' }),
      task('CV-23', { comments: ['Near the path'] }),
      task('CV-19', { owner: 'You', status: 3 }),
    ],
  });
});

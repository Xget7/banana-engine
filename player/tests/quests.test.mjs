import assert from 'node:assert/strict';
import test from 'node:test';
import { initialBoard, key } from '../quests/config.js';
import { mergeTickets } from '../quests/service.js';
import { board } from '../quests/types.js';
import { buildTicket, connectBoard, filterTickets, saveOutcome } from '../ticket-model.js';

test('invalid persisted records cannot reach the search, details or live job paths', () => {
  for (const invalid of [
    null,
    { checks: [null] },
    { comments: [1] },
    { title: null },
    { priority: 4 },
    { status: -1 },
    { jobId: 1 },
  ]) {
    const value = initialBoard();
    value.tickets[0] = invalid === null ? null : { ...value.tickets[0], ...invalid };
    assert.throws(() => board(value), /Invalid quest board/);
  }
  const value = initialBoard();
  value.tickets.push(value.tickets[0]);
  assert.throws(() => board(value), /Invalid quest board/);
});
test('the last usable board survives a broken storage update and a planner outcome round-trips', (t) => {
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
  const warnings = [];
  const model = connectBoard((message) => warnings.push(message));
  const value = model.load();
  assert.equal(value.tickets.length, 6);
  assert(model.save());
  saveOutcome({ quest: 'CV-24', kind: 'tree', status: 'kept' });
  const saved = model.load();
  assert.equal(saved.tickets[0].status, 3);
  assert.equal(filterTickets(model.tickets(), { query: 'wishing tree' })[0].owner, 'You');
  data.set(key, '{"tickets":[null],"next":25,"showExamples":true}');
  assert.equal(model.load(), saved);
  assert.equal(warnings.length, 1);
  assert.throws(() => saveOutcome({ quest: 'CV-24', kind: 'tree', status: 'removed' }));
  assert.match(data.get(key), /null/);
});

test('a linked job keeps its quest title and follows real pause and review state', () => {
  const store = initialBoard();
  const job = { id: 7, quest: 'CV-23', kind: 'bench', status: 'building', step: 1 };
  const recipe = ['Park bench', 'Frame', 'Seat'];
  const live = (paused) => buildTicket(job, recipe, paused);
  const merged = mergeTickets(store, [live(true)]);
  assert.equal(merged.length, store.tickets.length);
  const [ticket] = merged;
  assert.equal(ticket.title, 'Make a picnic stop');
  assert.equal(ticket.jobId, 7);
  assert.equal(ticket.paused, true);
  assert.equal(live(false).paused, false);
  job.paused = true;
  assert.equal(live(false).paused, true);
  job.status = 'review';
  assert.equal(live(true).paused, false);
  assert.equal(live(true).status, 2);
  assert.equal(store.tickets.find((t) => t.id === job.quest).status, 0);
});

test('legacy assignments clear without losing a saved quest or the creator assignment', () => {
  const store = initialBoard();
  store.tickets[0].owner = 'Retired';
  store.tickets[0].comments.push('Keep the path');
  store.tickets[1].owner = 'You';
  const [first, second] = board(store).tickets;
  assert.equal(first.owner, 'Unassigned');
  assert.deepEqual(first.comments, ['Keep the path']);
  assert.equal(second.owner, 'You');
});

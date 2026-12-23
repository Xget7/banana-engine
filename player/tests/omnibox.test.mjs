import assert from 'node:assert/strict';
import test from 'node:test';
import { describe, targetName, validHud } from '../interview/service/omnibox.js';
import { queuedTicket } from '../ticket-model.js';

const hud = {
  robots: [{ role: 'vfx', label: 'VFX Specialist', status: 'working' }],
  omnibox: { placeholder: 'Ask Banana anything' },
  todo: [
    {
      kind: 'capability',
      role: 'sfx',
      label: 'SFX Specialist',
      goal: 'Chime',
      reason: 'specialist_unavailable',
    },
    { kind: 'decision', id: 'win', goal: 'How does a round end?' },
  ],
};

test('only a complete hud turns on the single composer', () => {
  assert.equal(validHud(hud), true);
  const agent = { role: 'narrator', label: 'Narrator', state: 'working' };
  const roster = { version: 2, phase: 'building', agents: [agent] };
  assert.equal(validHud({ ...hud, roster }), true, 'a role nobody knows yet');
  const pending = (value) => ({ ...hud, omnibox: { ...hud.omnibox, pendingClarification: value } });
  assert.equal(validHud(pending({ id: 'a', question: 'Which?', options: ['One', 'Two'] })), true);
  assert.equal(validHud(pending({ id: 'a', candidates: [{ path: 'Workspace/Gate' }] })), true);
  for (const invalid of [
    undefined,
    null,
    {},
    { ...hud, omnibox: undefined },
    { ...hud, omnibox: { ...hud.omnibox, images: 0 } },
    { ...hud, robots: [null] },
    { ...hud, robots: [{ role: 'vfx', label: 'VFX Specialist', status: 'asleep' }] },
    { ...hud, todo: undefined },
    { ...hud, todo: [{ kind: 'capability', goal: 'Chime' }] },
    { ...hud, roster: null },
    { ...hud, roster: { ...roster, version: '2' } },
    { ...hud, roster: { ...roster, agents: [{ role: 'narrator' }] } },
    pending({ question: 'Which?', options: [] }),
    pending({ id: 'a', candidates: [{}] }),
  ])
    assert.equal(validHud(invalid), false);
});

test('targets read as names, without the unit prefix', () => {
  assert.equal(targetName('Workspace/B1a2b3c_GemStand'), 'Gem Stand');
  assert.equal(targetName('Workspace/B1a2b3c_Gate/Post#2'), 'Post#2');
});

test('each outcome maps to what the chat shows', () => {
  assert.deepEqual(describe({ kind: 'clarify', id: 'a', question: 'Which?' }), {
    question: 'a',
    reply: 'Which?',
  });
  assert.deepEqual(describe({ kind: 'clarify', id: 'a', question: 'One?', askedBy: 'planner' }), {
    question: 'a',
    reply: 'One?',
    asker: 'planner',
  });
  assert.deepEqual(describe({ kind: 'brief', brief: { summary: 'A race' }, askedBy: 'designer' }), {
    reply: 'A race',
    brief: 'A race',
    asker: 'designer',
  });
  assert.deepEqual(describe({ kind: 'point', id: 'a', candidates: [] }), {
    question: 'a',
    reply: 'Which one?',
  });
  assert.deepEqual(
    describe({ kind: 'preview', job: 'j', builders: ['vfx', 'ui'], deferred: hud.todo }),
    { build: { job: 'j', role: 'vfx' }, queued: hud.todo },
  );
  assert.deepEqual(describe({ kind: 'failed', reason: 'Out of attempts' }), {
    failure: 'Out of attempts',
  });
  assert.deepEqual(describe({ kind: 'stopped' }), { note: 'Stopped' });
  for (const invalid of [undefined, {}, { kind: 'toString' }, { kind: 'later' }])
    assert.throws(() => describe(invalid), /Invalid reply/);
});

test('deferred work says who it waits for and opens in chat once it can run', () => {
  const [work, decision] = hud.todo.map(queuedTicket);
  assert.equal(work.queued, 'Queued');
  assert.equal(work.chat, undefined);
  assert.equal(work.description, 'Waiting for SFX Specialist');
  const ready = queuedTicket({ ...hud.todo[0], reason: 'specialist_ready' }, 0);
  assert.equal(ready.queued, 'Ready');
  assert.equal(ready.chat, 'Chime');
  assert.equal(decision.queued, 'Question');
  assert.equal(decision.owner, 'You');
});

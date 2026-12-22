import assert from 'node:assert/strict';
import test from 'node:test';
import { crew, crewOrders } from '../interview/runtime/crew.js';

const job = (id, state, ...tasks) => ({
  id,
  state,
  tasks: tasks.map(([role, status, attempt = 1]) => ({
    role,
    state: status,
    attempt,
  })),
});
const step = (jobs, activity, robots) =>
  Object.fromEntries(crew(jobs, activity, robots).map((robot) => [robot.role, robot.step]));

test('each real task state is one step of the route', () => {
  assert.deepEqual(
    step([
      job('a', 'running', ['models', 'pending', 0], ['vfx', 'running'], ['ui', 'verified']),
      job('b', 'running', ['gameplay', 'waiting']),
    ]),
    { models: 'queue', vfx: 'work', ui: 'check', gameplay: 'asks' },
  );
  assert.deepEqual(step([job('a', 'review', ['models', 'verified'])]), {
    models: 'review',
  });
  assert.deepEqual(step([job('a', 'accepted', ['models', 'verified'])]), {
    models: 'done',
  });
  assert.deepEqual(step([job('a', 'blocked', ['models', 'failed'])]), {
    models: 'stuck',
  });
  assert.deepEqual(step([job('a', 'cancelled', ['models', 'cancelled'])]), {});
  assert.equal(crew([job('a', 'running', ['ui', 'running', 3])])[0].attempt, 3);
});

test('live work outranks finished work and the newest result wins', () => {
  const old = job('old', 'blocked', ['models', 'failed']);
  assert.deepEqual(step([job('new', 'running', ['models', 'running']), old]), {
    models: 'work',
  });
  const activity = {
    jobs: [
      { id: 'new', sequence: 2 },
      { id: 'old', sequence: 1 },
    ],
  };
  assert.deepEqual(step([job('new', 'accepted', ['models', 'verified']), old], activity), {
    models: 'done',
  });
  assert.deepEqual(step([old], undefined, [{ role: 'models', status: 'working' }]), {
    models: 'work',
  });
});

test('robots without a job show only that they work or wait', () => {
  const robots = [
    { role: 'planner', status: 'working' },
    { role: 'ui', status: 'waiting' },
    { role: 'map', status: 'stub' },
    { role: 'vfx', status: 'ready' },
  ];
  assert.deepEqual(step([], undefined, robots), {
    planner: 'work',
    ui: 'queue',
  });
});

test('a sent message brings the interviewer until a specialist works', () => {
  const steps = (jobs, robots) =>
    Object.fromEntries(crew(jobs, undefined, robots, true).map(({ role, step }) => [role, step]));
  assert.deepEqual(steps([]), { interviewer: 'greet' });
  assert.deepEqual(steps([job('a', 'running', ['models', 'pending', 0])]), {
    interviewer: 'greet',
    models: 'queue',
  });
  assert.deepEqual(steps([job('old', 'review', ['models', 'verified'])]), {
    interviewer: 'greet',
    models: 'review',
  });
  assert.deepEqual(steps([job('a', 'running', ['models', 'running'])]), { models: 'work' });
  assert.deepEqual(steps([], [{ role: 'planner', status: 'working' }]), { planner: 'work' });
});

test('a robot waits by its work until the creator decides', () => {
  const present = new Map();
  const review = {
    role: 'models',
    step: 'review',
    attempt: 1,
    job: 'a',
    center: [4, 0, -9],
    size: [6, 2],
  };
  assert.equal(crew([job('a', 'review', ['models', 'verified'])])[0].job, 'a');
  assert.deepEqual(crewOrders(present, [review]), [
    ['step', 'models', 'review', 1],
    ['post', 'models', 4, 0, -9, 6, 2],
  ]);
  assert.deepEqual(crewOrders(present, [review]), []);
  assert.deepEqual(crewOrders(present, [{ role: 'models', step: 'done', attempt: 1 }]), [
    ['leave', 'models', 'accepted'],
  ]);
  crewOrders(present, [review]);
  assert.deepEqual(crewOrders(present, []), [['leave', 'models', 'home']]);
});

test('Jev carries a review that no specialist holds', () => {
  const carried = (jobs, robots, ...ids) =>
    crew(
      jobs,
      undefined,
      robots,
      false,
      ids.map((id) => ({ job: id })),
    ).map(({ role, step, job }) => [role, step, job]);
  const held = job('a', 'review', ['models', 'verified']);
  assert.deepEqual(carried([held], [], 'a'), [['models', 'review', 'a']]);
  assert.deepEqual(carried([held], [], 'a', 'b'), [
    ['models', 'review', 'a'],
    ['planner', 'review', 'b'],
  ]);
  const busy = [{ role: 'planner', status: 'working' }];
  assert.deepEqual(carried([], busy, 'b'), [['planner', 'work', undefined]]);
  const queued = [{ role: 'planner', status: 'waiting' }];
  assert.deepEqual(carried([], queued, 'b'), [['planner', 'review', 'b']]);
});

test('a robot is in the scene only while it works', () => {
  const present = new Map();
  const at = (name, attempt = 1) => [{ role: 'models', step: name, attempt }];
  for (const idle of ['queue', 'check', 'done', 'stuck'])
    assert.deepEqual(crewOrders(present, at(idle)), [], idle);
  assert.deepEqual(crewOrders(present, at('work')), [['step', 'models', 'work', 1]]);
  assert.deepEqual(crewOrders(present, at('work')), []);
  assert.deepEqual(crewOrders(present, at('work', 2)), [['step', 'models', 'work', 2]]);
  assert.deepEqual(crewOrders(present, at('asks', 2)), [['step', 'models', 'asks', 2]]);
  assert.deepEqual(crewOrders(present, at('check', 2)), [['leave', 'models', 'passed']]);
  crewOrders(present, at('work'));
  assert.deepEqual(crewOrders(present, at('stuck')), [['leave', 'models', 'stuck']]);
  crewOrders(present, at('work'));
  assert.deepEqual(crewOrders(present, []), [['leave', 'models', 'home']]);
});

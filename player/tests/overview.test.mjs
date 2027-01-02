import assert from 'node:assert/strict';
import test from 'node:test';
import { connections, flows, lead, thingGroups } from '../interview/runtime/overview.js';

const task = (id, role, state, needs = [], attempt = 1) => ({
  id,
  role,
  state,
  needs,
  attempt,
  name: id,
  goal: id,
});
const shape = (flow) =>
  flow.stages.map((stage) =>
    stage.map(({ role, step, done, parts }) => [role, step, done, parts.length].join(' ')),
  );

test('a build reads from what starts to what waits, with the same robots in one stage', () => {
  const tasks = [
    task('interface', 'ui', 'pending', ['rules']),
    task('land', 'map', 'verified'),
    task('skillet', 'models', 'verified', ['land']),
    task('perch', 'models', 'verified', ['skillet', 'land']),
    task('rules', 'gameplay', 'failed', ['skillet', 'perch'], 3),
    task('effects', 'vfx', 'pending', ['rules']),
  ];
  const job = { id: 'arena', state: 'blocked', tasks };
  const [flow, ...others] = flows([job], [], [{ job: 'arena', request: 'Make an arena' }]);
  assert.deepEqual(others, []);
  assert.deepEqual(shape(flow), [
    ['map check 1 1'],
    ['models check 2 2'],
    ['gameplay stuck 0 1'],
    ['ui queue 0 1', 'vfx queue 0 1'],
  ]);
  assert.deepEqual([flow.title, flow.done, flow.total], ['Make an arena', 3, 6]);
  assert.deepEqual(flows([job]), [], 'a stopped build the host let go of is history');
  const lost = { job: 'cart', role: 'models', request: 'Make a cart', done: 2, total: 3 };
  assert.deepEqual(shape(flows([], [], [lost])[0]), [['models stuck 0 0']]);
});

test('a handoff between parallel robots stays visible when the same roles work again', () => {
  const tasks = [
    task('land', 'map', 'verified'),
    task('bridge', 'models', 'verified'),
    task('shore', 'map', 'running', ['bridge']),
    task('pier', 'models', 'running', ['land']),
    task('gate', 'gameplay', 'pending', ['shore', 'pier']),
  ];
  const [flow] = flows([{ id: 'port', state: 'running', tasks }]);
  assert.deepEqual(connections(flow.stages.flat()), [
    { from: 1, to: 2 },
    { from: 0, to: 3 },
    { from: 2, to: 4 },
    { from: 3, to: 4 },
  ]);
});

test('needs that point at each other or at nothing still show every task', () => {
  const tasks = [task('a', 'models', 'running', ['b']), task('b', 'ui', 'pending', ['a', 'gone'])];
  const [flow] = flows([{ id: 'loop', state: 'running', tasks }]);
  assert.equal(flow.total, 2);
});

test('who plans comes first and who checks joins the build', () => {
  const job = { id: 'gem', state: 'running', tasks: [task('gem', 'models', 'running')] };
  const team = [
    { role: 'models', step: 'work', attempt: 1, job: 'gem', progress: { step: 'writing' } },
    { role: 'planner', step: 'work', attempt: 1, request: 'Add a boat' },
    { role: 'testing', step: 'playtesting', attempt: 1 },
  ];
  const [planning, build] = flows([job], team);
  assert.deepEqual([planning.title, shape(planning)], ['Add a boat', [['planner work 0 0']]]);
  assert.deepEqual(shape(build), [['models work 0 1'], ['testing playtesting 0 0']]);
  assert.deepEqual(build.stages[0][0].progress, { step: 'writing' });
});

test('objects are grouped by how far they got and a long idea opens with its first sentence', () => {
  const things = [
    { name: 'Tub', state: 'planned' },
    { name: 'Tractor', state: 'live' },
    { name: 'Arch', state: 'planned' },
  ];
  assert.deepEqual(
    thingGroups(things).map(({ state, members }) => [state, members.map(({ name }) => name)]),
    [
      ['live', ['Tractor']],
      ['planned', ['Tub', 'Arch']],
    ],
  );
  assert.deepEqual(lead('Drive 2.5 miles. Then stop.'), {
    first: 'Drive 2.5 miles.',
    rest: 'Then stop.',
  });
  assert.deepEqual(lead('Just drive'), { first: 'Just drive', rest: '' });
});

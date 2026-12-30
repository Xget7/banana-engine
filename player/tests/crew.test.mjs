import assert from 'node:assert/strict';
import test from 'node:test';
import {
  buildArea,
  crew,
  crewOrders,
  holder,
  stepLabel,
  stepState,
} from '../interview/runtime/crew.js';

const job = (id, state, ...tasks) => ({
  id,
  state,
  tasks: tasks.map(([role, status, attempt = 1]) => ({
    role,
    state: status,
    attempt,
  })),
});
const step = (jobs, activity, agents) =>
  Object.fromEntries(crew(jobs, activity, agents).map((robot) => [robot.role, robot.step]));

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
  assert.deepEqual(step([old], undefined, [{ role: 'models', state: 'working' }]), {
    models: 'work',
  });
});

test('only the agents on the roster are here without a job', () => {
  const agents = [
    { role: 'planner', state: 'working' },
    { role: 'ui', state: 'queued' },
    { role: 'narrator', state: 'asking' },
    { role: 'map', state: 'later' },
  ];
  assert.deepEqual(step([], undefined, agents), {
    planner: 'work',
    ui: 'queue',
    narrator: 'asks',
  });
  assert.deepEqual(crew(), []);
});

test('whoever asks waits as itself, beside the work', () => {
  const running = job('a', 'running', ['models', 'running'], ['ui', 'pending', 0]);
  const asks = (role) => [{ role, state: 'asking' }];
  for (const role of ['planner', 'models', 'interviewer', 'narrator'])
    assert.deepEqual(step([], undefined, asks(role)), { [role]: 'asks' });
  assert.deepEqual(step([running], undefined, asks('planner')), {
    models: 'work',
    ui: 'queue',
    planner: 'asks',
  });
  assert.deepEqual(step([running], undefined, asks('models')), { models: 'asks', ui: 'queue' });
  const [, ui] = crew([running], undefined, [{ role: 'ui', state: 'working' }]);
  assert.deepEqual([ui.step, ui.job], ['work', 'a'], 'the roster is ahead of the job');
});

test('new work of a robot leaves its old review to the planner', () => {
  const held = job('old', 'review', ['models', 'verified']);
  const team = crew([held], undefined, [{ role: 'models', state: 'working' }], [{ job: 'old' }]);
  assert.deepEqual(
    team.map(({ role, step, job }) => [role, step, job]),
    [
      ['models', 'work', undefined],
      ['planner', 'review', 'old'],
    ],
  );
});

test('a robot between two turns stays in the scene', () => {
  const scene = new Map();
  crewOrders(scene, [{ role: 'planner', step: 'work', attempt: 1 }]);
  assert.deepEqual(crewOrders(scene, [{ role: 'planner', step: 'queue', attempt: 1 }]), [
    ['step', 'planner', 'queue', 1],
  ]);
  assert.deepEqual(crewOrders(scene, []), [['leave', 'planner', 'home']]);
});

test('an agent hands its work to the one it calls', () => {
  const at = (role, more) => ({ role, step: 'work', attempt: 1, ...more });
  const scene = new Map();
  crewOrders(scene, [at('designer')]);
  assert.deepEqual(crewOrders(scene, [at('planner')]), [
    ['step', 'planner', 'work', 1],
    ['leave', 'designer', 'handoff', 'planner'],
    ['activity', 'planner', 'starting'],
  ]);
  assert.deepEqual(
    crewOrders(scene, [at('map', { job: 'arena' }), at('ui', { job: 'arena' })]).filter(
      ([order]) => order === 'leave',
    ),
    [['leave', 'planner', 'handoff', 'map']],
  );
  assert.deepEqual(
    crewOrders(scene, [at('vfx')]).filter(([order]) => order === 'leave'),
    [
      ['leave', 'map', 'home'],
      ['leave', 'ui', 'home'],
    ],
    'a cancelled job is not passed on',
  );
  crewOrders(scene, [at('vfx', { job: 'late' })]);
  assert.deepEqual(crewOrders(scene, [at('sfx')])[0], ['leave', 'vfx', 'home']);
  assert.deepEqual(crewOrders(scene, []), [['leave', 'sfx', 'home']], 'nobody to hand it to');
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

test('the planner carries a review that no specialist holds', () => {
  const carried = (jobs, agents, ...ids) =>
    crew(
      jobs,
      undefined,
      agents,
      ids.map((id) => ({ job: id })),
    ).map(({ role, step, job }) => [role, step, job]);
  const held = job('a', 'review', ['models', 'verified']);
  assert.deepEqual(carried([held], [], 'a'), [['models', 'review', 'a']]);
  assert.deepEqual(carried([held], [], 'a', 'b'), [
    ['models', 'review', 'a'],
    ['planner', 'review', 'b'],
  ]);
  const busy = [{ role: 'planner', state: 'working' }];
  assert.deepEqual(carried([], busy, 'b'), [['planner', 'work', undefined]]);
  const queued = [{ role: 'planner', state: 'queued' }];
  assert.deepEqual(carried([], queued, 'b'), [['planner', 'review', 'b']]);
});

test('a robot with a job stays in the scene until the job ends', () => {
  const scene = new Map();
  const at = (name, attempt = 1) => [{ role: 'models', step: name, attempt, job: 'a' }];
  for (const over of ['done', 'stuck']) assert.deepEqual(crewOrders(scene, at(over)), [], over);
  const queued = [{ role: 'models', step: 'queue', attempt: 1 }];
  assert.deepEqual(crewOrders(scene, queued), [], 'nobody comes before there is a job');
  assert.deepEqual(crewOrders(scene, at('queue')), [['step', 'models', 'queue', 1]]);
  assert.deepEqual(crewOrders(scene, at('work')), [
    ['step', 'models', 'work', 1],
    ['activity', 'models', 'starting'],
  ]);
  assert.deepEqual(crewOrders(scene, at('work')), []);
  assert.deepEqual(crewOrders(scene, at('work', 2)), [['step', 'models', 'work', 2]]);
  assert.deepEqual(crewOrders(scene, at('asks', 2)), [['step', 'models', 'asks', 2]]);
  assert.deepEqual(crewOrders(scene, at('check', 2)), [['step', 'models', 'check', 2]]);
  assert.deepEqual(crewOrders(scene, at('done', 2)), [['leave', 'models', 'passed']]);
  crewOrders(scene, at('work'));
  assert.deepEqual(crewOrders(scene, at('stuck')), [['leave', 'models', 'stuck']]);
  crewOrders(scene, at('work'));
  assert.deepEqual(crewOrders(scene, []), [['leave', 'models', 'home']]);
});

test('a change of activity reaches the robot without restarting its route for every line', () => {
  const scene = new Map();
  const worker = { role: 'vfx', step: 'work', attempt: 1, center: [1, 2, 3], size: [8, 6] };
  const activity = (step, made) => crewOrders(scene, [{ ...worker, progress: { step, made } }]);
  activity('thinking');
  assert.deepEqual(activity('writing', 1), [['activity', 'vfx', 'writing']]);
  assert.deepEqual(activity('writing', 2), []);
  assert.deepEqual(activity('checking'), [['activity', 'vfx', 'checking']]);
});

test('a robot says only what the host reports', () => {
  const says = (progress, attempt = 1, step = 'work') => stepLabel({ step, attempt, progress });
  assert.equal(says(), 'Working');
  assert.equal(says({ step: 'thinking' }), 'Thinking');
  assert.equal(says({ step: 'writing' }), 'Building');
  assert.equal(says({ step: 'writing', made: 1, unit: 'parts' }), 'Building 1 part');
  assert.equal(says({ step: 'writing', made: 40, unit: 'lines' }), 'Building 40 lines');
  assert.equal(says({ step: 'writing', made: 3, unit: 'parts' }, 2), 'Repairing 3 parts');
  assert.equal(says({ step: 'writing', made: 3, unit: 'parts' }, 1, 'asks'), 'Needs you');
});

test('thinking has a state of its own', () => {
  const state = (progress, attempt = 1, step = 'work') => stepState({ step, attempt, progress });
  assert.equal(state({ step: 'thinking' }), 'think');
  assert.equal(state({ step: 'writing' }), 'work');
  assert.equal(state(), 'work');
  assert.equal(state({ step: 'thinking' }, 2), 'repair');
  assert.equal(state({ step: 'thinking' }, 1, 'asks'), 'asks');
});

test('a robot that playtests says so and holds the console in the scene', () => {
  const jobs = [job('a', 'running', ['models', 'running'])];
  for (const agent of [
    { role: 'models', state: 'playtesting' },
    { role: 'models', state: 'working', step: 'playtesting' },
  ]) {
    const [robot] = crew(jobs, undefined, [agent]);
    assert.deepEqual([robot.step, robot.job], ['playtesting', 'a']);
    assert.equal(stepLabel(robot), "I'm playtesting the game");
    assert.equal(stepState(robot), 'playtesting');
    const scene = new Map();
    assert.deepEqual(crewOrders(scene, [robot]), [['step', 'models', 'playtesting', 1]]);
    assert.deepEqual(crewOrders(scene, [{ ...robot, step: 'work' }]), [
      ['step', 'models', 'work', 1],
      ['activity', 'models', 'starting'],
    ]);
  }
  assert.deepEqual(step([], undefined, [{ role: 'testing', state: 'playtesting' }]), {
    testing: 'playtesting',
  });
});

test('a robot works around the place it builds on', () => {
  const area = { center: [40, 6, -20], size: [12, 10, 8] };
  const ground = { center: [40, 1, -20], size: [12, 8] };
  const blueprint = { center: [4, 0, -9], size: [6, 2] };
  assert.deepEqual(buildArea(area, blueprint), ground);
  assert.deepEqual(buildArea(undefined, blueprint), blueprint);
  assert.deepEqual(buildArea({ center: [1, 2], size: [1, 1, 1] }, blueprint), blueprint);
  assert.deepEqual(buildArea(), { center: undefined, size: undefined });
  for (const step of ['work', 'playtesting']) {
    const robot = { role: 'models', step, attempt: 1 };
    const scene = new Map();
    assert.deepEqual(crewOrders(scene, [{ ...robot, ...buildArea() }]), [
      ['step', 'models', step, 1],
      ...(step === 'work' ? [['activity', 'models', 'starting']] : []),
    ]);
    const placed = [
      ['step', 'models', step, 1],
      ['post', 'models', 40, 1, -20, 12, 8],
    ];
    assert.deepEqual(crewOrders(scene, [{ ...robot, ...buildArea(area) }]), placed);
    assert.deepEqual(crewOrders(scene, [{ ...robot, ...buildArea(area) }]), []);
  }
});

test('planned work has a short name and a direct request has none', () => {
  const plan = job('a', 'running', ['models', 'running'], ['map', 'running']);
  Object.assign(plan.tasks[0], { name: 'Bot back wall', goal: 'Long' });
  plan.tasks[1].goal = 'First line\nmore';
  assert.deepEqual(
    crew([plan]).map(({ work }) => work),
    ['Bot back wall', 'First line'],
  );
  const only = job('a', 'running', ['models', 'running']);
  only.tasks[0].goal = 'make me an arena';
  assert.equal(crew([only])[0].work, undefined);
});

test('a stale review for a job that already left review never spawns the planner', () => {
  for (const state of ['ready', 'accepted']) {
    const team = crew(
      [job('tractor', state, ['models', 'verified'])],
      undefined,
      [],
      [{ job: 'tractor' }],
    );
    assert.equal(
      team.some(({ role }) => role === 'planner'),
      false,
      `planner should not appear while job is ${state}`,
    );
    assert.equal(holder(team, 'tractor'), 'models');
  }
});

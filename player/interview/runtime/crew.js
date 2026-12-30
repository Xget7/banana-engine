const taskSteps = {
  pending: 'queue',
  running: 'work',
  waiting: 'asks',
  verified: 'check',
};
const urgency = ['done', 'stuck', 'review', 'check', 'queue', 'work', 'playtesting', 'asks'];
const agentSteps = { working: 'work', queued: 'queue', asking: 'asks', playtesting: 'playtesting' };

const finishes = { done: 'passed', stuck: 'stuck' };

const labels = {
  playtesting: "I'm playtesting the game",
  asks: 'Needs you',
  review: 'Ready for review',
  queue: 'Up next',
  check: 'Part finished',
};
export const building = ({ step }) => step === 'work' || step === 'playtesting';
export const working = (robot) => building(robot) || robot.step === 'asks';
// A robot with a job stays until its work changes the world. Without one it only holds a place.
export const present = ({ step, job }) =>
  building({ step }) ||
  (step === 'queue' || step === 'check' ? !!job : Object.hasOwn(labels, step));
export function stepState({ step, attempt, progress }) {
  if (step !== 'work') return step;
  if (attempt > 1) return 'repair';
  return progress?.step === 'thinking' ? 'think' : step;
}
const actions = {
  choosing: 'Choosing',
  lookup: 'Looking up',
  thinking: 'Thinking',
  writing: 'Building',
  checking: 'Checking',
};
export function stepLabel(robot) {
  if (labels[robot.step]) return labels[robot.step];
  const { step, made, unit } = robot.progress ?? {};
  const action = stepState(robot) === 'repair' ? 'Repairing' : (actions[step] ?? 'Working');
  if (!made || !unit) return action;
  return `${action} ${made} ${made === 1 ? unit.slice(0, -1) : unit}`;
}

const subjects = {
  interviewer: 'the brief',
  designer: 'the layout',
  planner: 'tasks',
  models: 'the model',
  map: 'the map',
  gameplay: 'rules',
  ui: 'the UI',
  vfx: 'effects',
  sfx: 'sound',
  animation: 'motion',
  testing: 'tests',
  supervisor: 'a fix',
};
function activityOf({ step, attempt, progress }) {
  if (step !== 'work') return;
  if (progress?.step === 'writing' && attempt > 1) return 'repair';
  if (progress?.step === 'lookup') return 'choosing';
  return progress?.step ?? 'starting';
}

export function caption(robot) {
  const activity = activityOf(robot);
  if (!activity) return stepLabel(robot);
  const { step, made, unit } = robot.progress ?? {};
  const subject = subjects[robot.role];
  if (step === 'lookup') return 'Looking up details';
  if (activity === 'starting') return robot.attempt > 1 ? 'Repairing' : 'Getting started';
  if (activity === 'choosing') return 'Preparing';
  if (activity === 'thinking' && robot.attempt > 1) return 'Planning a fix';
  if (activity === 'thinking' && subject) return 'Planning ' + subject;
  if (activity === 'checking' && subject) return 'Checking ' + subject;
  if (activity === 'writing') {
    const verb = { lines: 'Writing', parts: 'Building', tasks: 'Planning' }[unit];
    if (made && verb) return `${verb} ${made} ${made === 1 ? unit.slice(0, -1) : unit}`;
    if (subject) return (robot.role === 'planner' ? 'Listing ' : 'Building ') + subject;
  }
  return stepLabel(robot);
}

function stepOf(job, task) {
  if (job.state === 'cancelled' || task.state === 'cancelled') return;
  if (job.state === 'accepted') return 'done';
  if (job.state === 'blocked' || task.state === 'failed') return 'stuck';
  if (job.state === 'review') return 'review';
  return taskSteps[task.state];
}

export const carrier = 'planner';
export const holder = (team, job) =>
  team.find((robot) => robot.job === job && robot.step === 'review')?.role ??
  team.find((robot) => robot.job === job)?.role ??
  carrier;

// `agents` is who the host says is here. Jobs add what became of their work.
export function crew(jobs = [], activity, agents = [], reviews = []) {
  const order = new Map(activity?.jobs?.map(({ id, sequence }) => [id, sequence]));
  const found = new Map();
  for (const [index, job] of jobs.entries()) {
    const sequence = order.get(job.id) ?? index;
    for (const task of job.tasks) {
      const step = stepOf(job, task);
      if (!step) continue;
      const rank = urgency.indexOf(step);
      const ended = rank < 2;
      const last = found.get(task.role);
      const newer = last && ended && last.ended ? sequence >= last.sequence : rank > last?.rank;
      if (!last || newer)
        found.set(task.role, {
          role: task.role,
          step,
          attempt: Math.max(1, task.attempt),
          work: job.tasks.length > 1 ? (task.name ?? task.goal?.split('\n')[0]) : undefined,
          job: job.id,
          rank,
          ended,
          sequence,
        });
    }
  }
  for (const { role, state, step: doing } of agents) {
    const step = agentSteps[doing === 'playtesting' ? doing : state];
    const last = found.get(role);
    if (!step) continue;
    if (!last || last.ended) found.set(role, { role, step, attempt: 1 });
    // The host tells a turn before its job does.
    else if (step !== 'queue' && urgency.indexOf(step) > last.rank)
      found.set(role, last.step === 'review' ? { role, step, attempt: 1 } : { ...last, step });
  }
  const team = [...found.values()].map(({ role, step, attempt, work, job }) => ({
    role,
    step,
    attempt,
    work,
    job,
  }));
  const stateByJob = new Map(jobs.map(({ id, state }) => [id, state]));
  const carried = reviews.findLast(
    ({ job }) =>
      (!stateByJob.has(job) || stateByJob.get(job) === 'review') && holder(team, job) === carrier,
  );
  if (carried && !team.some((robot) => robot.role === carrier && present(robot))) {
    const idle = team.findIndex(({ role }) => role === carrier);
    if (idle >= 0) team.splice(idle, 1);
    team.push({ role: carrier, step: 'review', attempt: 1, job: carried.job });
  }
  return team;
}

const triple = (value) =>
  Array.isArray(value) && value.length === 3 && value.every(Number.isFinite);

export function buildArea(area, box) {
  if (triple(area?.center) && triple(area.size)) {
    const [x, y, z] = area.center;
    const [width, height, depth] = area.size;
    return { center: [x, y - height / 2, z], size: [width, depth] };
  }
  return { center: box?.center, size: box?.size };
}

export function crewOrders(scene, next) {
  const orders = [];
  const givers = [];
  const found = new Map(next.map((robot) => [robot.role, robot]));
  for (const [role, last] of scene) {
    const robot = found.get(role);
    // Whoever is up next stays instead of leaving and coming back.
    if (robot && (present(robot) || robot.step === 'queue')) continue;
    scene.delete(role);
    const accepted = robot?.step === 'done' && last.step === 'review';
    if (working(last) && !last.job && !finishes[robot?.step]) givers.push(role);
    else orders.push(['leave', role, accepted ? 'accepted' : (finishes[robot?.step] ?? 'home')]);
  }
  for (const robot of next) {
    if (!present(robot) && !(robot.step === 'queue' && scene.has(robot.role))) continue;
    const { role, attempt, job, center = [], size = [] } = robot;
    const { step } = robot;
    const state = [step, attempt, ...center, ...size].join(' ');
    const activity = activityOf(robot);
    const last = scene.get(role);
    if (last) last.job = job;
    if (last?.state === state && last.activity === activity) continue;
    scene.set(role, { step, state, activity, job });
    const giver = building(robot) && !(last && working(last)) && givers.shift();
    if (last?.state !== state) {
      orders.push(['step', role, step, attempt]);
      if (center.length) orders.push(['post', role, ...center, ...size]);
    }
    if (giver) orders.push(['leave', giver, 'handoff', role]);
    if (activity && activity !== last?.activity) orders.push(['activity', role, activity]);
  }
  for (const role of givers) orders.push(['leave', role, 'home']);
  return orders;
}

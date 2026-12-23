const taskSteps = {
  pending: 'queue',
  running: 'work',
  waiting: 'asks',
  verified: 'check',
};
const urgency = ['done', 'stuck', 'review', 'check', 'queue', 'work', 'asks'];
const robotSteps = { working: 'work', waiting: 'queue' };

const finishes = { done: 'passed', stuck: 'stuck' };

const labels = {
  greet: 'Getting ready',
  asks: 'Needs you',
  review: 'Ready for review',
  queue: 'Up next',
  check: 'Part finished',
};
// The scene has no pose of its own for a robot between two steps.
const poses = { queue: 'greet', check: 'greet' };
const thinkers = new Set(['interviewer', 'designer', 'planner']);
export const working = ({ step }) => step === 'work' || step === 'asks';
// A robot with a job stays until its work changes the world. Without one it only holds a place.
export const present = ({ step, job }) =>
  step === 'work' || (poses[step] ? !!job : Object.hasOwn(labels, step));
// The interviewer hands the request over once somebody builds it.
export const building = (robot) => working(robot) && !thinkers.has(robot.role);
export function stepState({ step, attempt, progress }) {
  if (step !== 'work') return step;
  if (attempt > 1) return 'repair';
  return progress?.step === 'thinking' ? 'think' : step;
}
const actions = {
  choosing: 'Choosing',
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

function stepOf(job, task) {
  if (job.state === 'cancelled' || task.state === 'cancelled') return;
  if (job.state === 'accepted') return 'done';
  if (job.state === 'blocked' || task.state === 'failed') return 'stuck';
  if (job.state === 'review') return 'review';
  return taskSteps[task.state];
}

export const carrier = 'planner';
export const holder = (team, job) =>
  team.find((robot) => robot.job === job && robot.step === 'review')?.role ?? carrier;

// `host` is what the `speaker` does for the creator: 'greet' a new message or wait with 'asks'.
export function crew(
  jobs = [],
  activity,
  robots = [],
  host,
  reviews = [],
  speaker = 'interviewer',
) {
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
  for (const { role, status } of robots) {
    const step = robotSteps[status];
    if (step && (!found.has(role) || found.get(role).ended))
      found.set(role, { role, step, attempt: 1 });
  }
  const team = [...found.values()].map(({ role, step, attempt, work, job }) => ({
    role,
    step,
    attempt,
    work,
    job,
  }));
  const carried = reviews.findLast(({ job }) => holder(team, job) === carrier);
  if (carried && !team.some((robot) => robot.role === carrier && present(robot))) {
    const idle = team.findIndex(({ role }) => role === carrier);
    if (idle >= 0) team.splice(idle, 1);
    team.push({ role: carrier, step: 'review', attempt: 1, job: carried.job });
  }
  if (!host || (host === 'greet' && team.some(building))) return team;
  if (team.some((robot) => robot.role === speaker && working(robot))) return team;
  const others = team.filter(({ role }) => role !== speaker);
  return [{ role: speaker, step: host, attempt: 1 }, ...others];
}

export function crewOrders(scene, next) {
  const orders = [];
  const found = new Map(next.map((robot) => [robot.role, robot]));
  for (const [role, last] of scene) {
    const robot = found.get(role);
    if (robot && present(robot)) continue;
    scene.delete(role);
    const accepted = robot?.step === 'done' && last.startsWith('review');
    orders.push(['leave', role, accepted ? 'accepted' : (finishes[robot?.step] ?? 'home')]);
  }
  for (const robot of next.filter(present)) {
    const { role, attempt, center = [], size = [] } = robot;
    const step = poses[robot.step] ?? robot.step;
    const state = [step, attempt, ...center, ...size].join(' ');
    if (scene.get(role) === state) continue;
    scene.set(role, state);
    orders.push(['step', role, step, attempt]);
    if (center.length) orders.push(['post', role, ...center, ...size]);
  }
  return orders;
}

const taskSteps = {
  pending: 'queue',
  running: 'work',
  waiting: 'asks',
  verified: 'check',
};
const urgency = ['done', 'stuck', 'review', 'check', 'queue', 'work', 'asks'];
const robotSteps = { working: 'work', waiting: 'queue' };

const finishes = { check: 'passed', done: 'passed', stuck: 'stuck' };

const labels = { greet: 'Getting ready', asks: 'Needs you', review: 'Ready for review' };
export const working = ({ step }) => step === 'work' || step === 'asks';
export const present = ({ step }) => step === 'work' || Object.hasOwn(labels, step);
export const stepState = ({ step, attempt }) => (step === 'work' && attempt > 1 ? 'repair' : step);
const actions = {
  choosing: 'Choosing',
  thinking: 'Thinking',
  writing: 'Writing',
  checking: 'Checking',
};
export function stepLabel(robot) {
  if (labels[robot.step]) return labels[robot.step];
  const { step, made, unit } = robot.progress ?? {};
  const action = stepState(robot) === 'repair' ? 'Repairing' : (actions[step] ?? 'Working');
  if (!made || !unit) return action;
  return `${action} ${made} ${made === 1 ? unit.slice(0, -1) : unit}`;
}

export function workName({ writes, goal }) {
  const last = writes?.[0]?.split('/').at(-1);
  if (!last) return goal?.split('\n')[0];
  const words = last
    .replace(/[_-]+/g, ' ')
    .replace(/([a-z\d])([A-Z])/g, '$1 $2')
    .toLowerCase();
  return words[0].toUpperCase() + words.slice(1);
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

export function crew(jobs = [], activity, robots = [], sent = false, reviews = []) {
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
          work: job.tasks.length > 1 ? workName(task) : undefined,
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
  if (!sent || team.some(working)) return team;
  return [{ role: 'interviewer', step: 'greet', attempt: 1 }, ...team];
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
    const { role, step, attempt, center = [], size = [] } = robot;
    const state = [step, attempt, ...center, ...size].join(' ');
    if (scene.get(role) === state) continue;
    scene.set(role, state);
    orders.push(['step', role, step, attempt]);
    if (center.length) orders.push(['post', role, ...center, ...size]);
  }
  return orders;
}

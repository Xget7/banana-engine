const steps = {
  pending: 'queue',
  running: 'work',
  waiting: 'asks',
  verified: 'check',
  failed: 'stuck',
};
const urgency = ['check', 'queue', 'review', 'work', 'asks', 'stuck'];
const helpers = ['testing', 'supervisor'];

function stepOf(job, { state }) {
  if (job.state === 'review') return 'review';
  return steps[state];
}

function levels(tasks) {
  const known = new Map(tasks.map((task) => [task.id, task]));
  const depths = new Map();
  function depth(id, above = []) {
    if (depths.has(id)) return depths.get(id);
    const needs = (known.get(id).needs ?? []).filter(
      (need) => known.has(need) && !above.includes(need) && need !== id,
    );
    const found = Math.max(-1, ...needs.map((need) => depth(need, [...above, id]))) + 1;
    depths.set(id, found);
    return found;
  }
  const rows = Map.groupBy(tasks, ({ id }) => depth(id));
  return [...rows].toSorted(([a], [b]) => a - b).map(([, row]) => row);
}

function stagesOf(job) {
  const tasks = job.tasks.filter(({ state }) => state !== 'cancelled');
  const stages = [];
  for (const row of levels(tasks)) {
    const roles = Map.groupBy(row, ({ role }) => role);
    const last = stages.at(-1);
    if (last?.length === 1 && roles.size === 1 && roles.has(last[0].role))
      last[0].tasks.push(...row);
    else stages.push([...roles].map(([role, tasks]) => ({ role, tasks: [...tasks] })));
  }
  return stages.map((stage) =>
    stage.map(({ role, tasks }) => {
      const parts = tasks.map((task) => ({
        id: task.id,
        needs: task.needs ?? [],
        name: task.name ?? task.goal.split('\n')[0],
        step: stepOf(job, task),
        attempt: task.attempt,
      }));
      const lead = parts.toSorted((a, b) => urgency.indexOf(b.step) - urgency.indexOf(a.step))[0];
      return {
        role,
        step: lead.step,
        attempt: Math.max(1, lead.attempt),
        done: tasks.filter(({ state }) => state === 'verified').length,
        parts,
      };
    }),
  );
}

export function connections(cells) {
  const owners = new Map();
  const links = [];
  for (const [to, { parts }] of cells.entries()) {
    const from = new Set(parts.flatMap((part) => part.needs).map((id) => owners.get(id)));
    for (const row of from) {
      if (row !== undefined) links.push({ from: row, to });
    }
    for (const { id } of parts) owners.set(id, to);
  }
  return links;
}

export function flows(jobs = [], team = [], stuck = []) {
  const shown = jobs.filter(
    ({ id, state }) =>
      ['running', 'ready', 'review'].includes(state) ||
      (state === 'blocked' && stuck.some(({ job }) => job === id)),
  );
  const found = shown.map((job) => {
    const stages = stagesOf(job);
    const parts = stages.flat().flatMap(({ parts }) => parts);
    const stopped = stuck.find((item) => item.job === job.id);
    return {
      job: job.id,
      state: job.state,
      stopped,
      title: team.find((robot) => robot.job === job.id)?.request ?? stopped?.request,
      done: stages.flat().reduce((sum, { done }) => sum + done, 0),
      total: parts.length,
      stages: stages.map((stage) =>
        stage.map((cell) => {
          const robot = team.find(({ role, job: own }) => role === cell.role && own === job.id);
          return robot?.step === cell.step ? { ...cell, progress: robot.progress } : cell;
        }),
      ),
    };
  });
  for (const item of stuck)
    if (!shown.some(({ id }) => id === item.job))
      found.push({
        job: item.job,
        state: 'blocked',
        stopped: item,
        title: item.request,
        done: item.done,
        total: item.total,
        stages: [[{ role: item.role, step: 'stuck', attempt: 1, done: 0, parts: [] }]],
      });
  const covered = new Set(
    found.flatMap(({ stages }) => stages.flat().map(({ role, step }) => role + ' ' + step)),
  );
  const alone = team.filter((robot) => !covered.has(robot.role + ' ' + robot.step));
  const cell = ({ role, step, attempt, progress, job }) => ({
    role,
    step,
    attempt,
    progress,
    job,
    done: 0,
    parts: [],
  });
  const running = found.find(({ state }) => state === 'running');
  const helping = running ? alone.filter(({ role }) => helpers.includes(role)) : [];
  if (helping.length) running.stages.push(helping.map(cell));
  const planning = alone.filter((robot) => !helping.includes(robot));
  if (planning.length)
    found.unshift({
      job: '',
      state: 'planning',
      title: planning[0].request,
      done: 0,
      total: 0,
      stages: planning.map((robot) => [cell(robot)]),
    });
  return found;
}

export const thingStates = {
  live: 'In the game',
  building: 'Building',
  stuck: 'Stuck',
  ready: 'Built',
  planned: 'Planned',
};
export const thingGroups = (things) =>
  Object.keys(thingStates).flatMap((state) => {
    const members = things.filter((thing) => thing.state === state);
    return members.length ? [{ state, members }] : [];
  });

export function lead(text) {
  const [first] = text.match(/^.*?[.!?](?=\s)/s) ?? [text];
  return { first, rest: text.slice(first.length).trim() };
}

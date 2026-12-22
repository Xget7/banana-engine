import { initialBoard, mergeTickets, readBoard, writeBoard } from './quests/service.js';

export { changedBoard, saveOutcome } from './quests/service.js';

export function connectBoard(warn) {
  let store;
  function load() {
    try {
      store = readBoard();
    } catch {
      warn('Could not read local tickets.');
    }
    store ??= initialBoard();
    return store;
  }
  function save() {
    try {
      writeBoard(store);
      return true;
    } catch {
      warn('Browser storage unavailable. Changes will last until you leave this page.');
      return false;
    }
  }
  return {
    load,
    save,
    find: (id) => store.tickets.find((t) => t.id === id),
    tickets: (session) => mergeTickets(store, session?.tickets() || []),
  };
}
export const stages = ['Ideas', 'Building', 'Try it', 'Done!'];
export const owners = ['Unassigned', 'You'];
export const priorities = ['Low', 'Medium', 'High', 'Urgent'];
export const labels = ['World', 'Gameplay', 'Lighting', 'Navigation', 'Scripting', 'UI'];
export const builds = {
  bench: 'Park bench',
  tree: 'Potted tree',
  lights: 'Street lights',
  path: 'Lighted path',
};
export function filterTickets(
  tickets,
  { query = '', status = '', owner = '', priority = '', tag = '' },
) {
  const term = query.trim().toLowerCase();
  return tickets.filter(
    (t) =>
      (status === '' || t.status === Number(status)) &&
      (!owner || t.owner === owner) &&
      (priority === '' || t.priority === Number(priority)) &&
      (!tag || t.tag === tag) &&
      [
        t.id,
        t.title,
        t.description,
        t.owner,
        t.tag,
        ...t.checks.map((c) => c.text),
        ...t.comments,
      ].some((value) => value.toLowerCase().includes(term)),
  );
}

const queueTags = { map: 'World', models: 'World', ui: 'UI', vfx: 'Lighting' };
export function queuedTicket(item, index) {
  const { kind, goal, role, label, reason } = item;
  const decision = kind === 'decision';
  const ready = decision || reason === 'specialist_ready';
  return {
    id: decision ? 'ASK-' + item.id : 'NEXT-' + role + '-' + (index + 1),
    queued: decision ? 'Question' : ready ? 'Ready' : 'Queued',
    chat: ready ? (decision ? '' : goal) : undefined,
    goal,
    title: goal.length > 140 ? goal.slice(0, 139).trimEnd() + '…' : goal,
    description: decision
      ? 'Waiting for you'
      : ready
        ? label + ' is ready'
        : 'Waiting for ' + label,
    owner: decision ? 'You' : label,
    priority: 1,
    tag: queueTags[role] || 'Gameplay',
    checks: [],
    comments: [],
    status: 0,
  };
}

export function buildTicket(job, recipe, paused) {
  const { id, step, status, checked } = job;
  const held = status === 'building' && Boolean(paused || job.paused);
  return {
    id: job.quest || 'RUN-' + id,
    jobId: id,
    title: recipe[0],
    kind: job.kind,
    owner: 'You',
    priority: 1,
    tag: 'World',
    comments: [],
    status: { building: 1, review: 2, kept: 3 }[status],
    checked,
    paused: held,
    description:
      status === 'building'
        ? held
          ? 'Paused'
          : 'Building'
        : status === 'kept'
          ? 'Accepted in this session.'
          : 'Ready to try!',
    checks: recipe.slice(1).map((text, i) => ({ text, done: i < step })),
  };
}

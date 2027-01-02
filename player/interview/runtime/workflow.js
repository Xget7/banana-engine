import {
  validGame,
  validHud,
  validPhotos,
  validReview,
  validRoster,
  validStuck,
} from '../service/omnibox.js';
import { command, post } from '../service/turn.js';

const jobStates = ['running', 'ready', 'review', 'accepted', 'cancelled', 'blocked'];
const taskStates = ['pending', 'running', 'verified', 'waiting', 'failed', 'cancelled'];
export const roles = {
  gameplay: 'Gameplay',
  models: '3D Models',
  vfx: 'VFX',
  ui: 'UI',
  map: 'Map',
  sfx: 'SFX',
  animation: 'Animation',
};

function records(items, valid) {
  if (!Array.isArray(items)) return false;
  const ids = new Set();
  for (const item of items) {
    if (typeof item?.id !== 'string' || !item.id.trim() || ids.has(item.id) || !valid(item))
      return false;
    ids.add(item.id);
  }
  return true;
}
function task(item) {
  return (
    typeof item.role === 'string' &&
    !!item.role.trim() &&
    taskStates.includes(item.state) &&
    (item.location === undefined ||
      (Array.isArray(item.location) &&
        item.location.length === 3 &&
        item.location.every((value) => Number.isFinite(value) && Math.abs(value) <= 1000000))) &&
    (item.requests === undefined ||
      (item.state === 'waiting' &&
        Array.isArray(item.requests) &&
        item.requests.length > 0 &&
        item.requests.length <= 8 &&
        item.requests.every(
          (line) => typeof line === 'string' && !!line.trim() && line.length <= 500,
        ))) &&
    (item.needs === undefined ||
      (Array.isArray(item.needs) && item.needs.every((need) => typeof need === 'string'))) &&
    typeof item.goal === 'string' &&
    !!item.goal.trim() &&
    item.goal.length <= 2000 &&
    Number.isSafeInteger(item.attempt) &&
    item.attempt >= 0
  );
}

export async function robotThread(job, task, turn, signal) {
  const response = await post(
    { action: 'robot', job, task, ...turn },
    AbortSignal.any([AbortSignal.timeout(50000), ...(signal ? [signal] : [])]),
  );
  if (!response.ok) throw Error('Chat unavailable');
  const thread = await response.json();
  if (
    !Array.isArray(thread?.rows) ||
    !thread.rows.every(
      (row) =>
        Number.isSafeInteger(row?.seq) &&
        (typeof row.activity === 'string' ||
          (typeof row.message === 'string' && typeof row.answer === 'string')),
    )
  )
    throw Error('Invalid conversation');
  return thread;
}

export async function workflow(data, signal) {
  const response = await post(data, signal);
  if (response.status === 503) return null;
  if (!response.ok) throw Error('Workflow unavailable');
  const body = await response.json();
  if (!records(body?.jobs, (job) => jobStates.includes(job.state) && records(job.tasks, task)))
    throw Error('Invalid workflow response');
  return body.jobs;
}

export const rateBuild = ({ job, version, score, robots, comment }) =>
  command({ action: 'rate', job, version, score, robots, comment });
export const draw = (id, message, base) => command({ action: 'ui', id, message, base });
export const undo = (revision) => command({ action: 'undo', revision });
export async function approve({ job, approval }) {
  try {
    return await command({ action: 'approve', job, approval });
  } catch (error) {
    await command({ action: 'preview', job });
    throw error;
  }
}

async function snapshot() {
  for (const delay of [0, 300, 1200]) {
    if (delay) await wait(delay + Math.random() * delay);
    const response = await post({ action: 'live' }, AbortSignal.timeout(10000)).catch(() => null);
    if (response && ![502, 503, 504].includes(response.status)) return response;
  }
  return null;
}

export async function live() {
  const response = await snapshot();
  if (!response?.ok) return null;
  const body = await response.json();
  const text = (value) => typeof value === 'string' && !!value;
  const valid =
    Number.isSafeInteger(body?.revision) &&
    [body.units, body.reviews].every(
      (list) => Array.isArray(list) && list.every(({ job, label }) => text(job) && text(label)),
    ) &&
    body.units.every(({ id }) => text(id)) &&
    validStuck(body.stuck) &&
    body.reviews.every((review) => text(review.approval) && validReview(review));
  if (!valid) throw Error('Invalid live work');
  const drafts = body.drafts?.map((draft) =>
    validPhotos(draft.photos) ? draft : { ...draft, photos: undefined },
  );
  return {
    ...body,
    drafts,
    game: validGame(body.game) ? body.game : undefined,
    hud: validHud(body.hud) ? body.hud : undefined,
  };
}

// The stream sends the whole roster on every connection and after every change.
export function hud({ state, roster }) {
  const stream = new EventSource('/api/hud');
  stream.addEventListener('state', ({ data }) => state(JSON.parse(data)));
  stream.addEventListener('roster', ({ data }) => {
    const told = JSON.parse(data);
    if (validRoster(told)) roster(told);
  });
  return () => stream.close();
}

const wait = (ms) => new Promise((done) => setTimeout(done, ms));
async function upload(unit) {
  const response = await post({ action: 'model', unit });
  if (!response.ok) throw Error('Model unavailable');
  const body = await response.blob();
  for (;;) {
    const inspected = await fetch('/model-inspect', {
      method: 'POST',
      headers: { 'content-type': 'application/octet-stream' },
      body,
    });
    if (inspected.status === 429) {
      await wait(500);
      continue;
    }
    const report = await inspected.json();
    if (!inspected.ok) throw Error(report.error);
    return report.id;
  }
}

export function mountUnits({ fire, ready }) {
  const mounted = new Map();
  const reports = new Map();
  let wanted = [];
  let running = false;
  let listener = () => {};
  function mark(id, state) {
    if (state) mounted.set(id, state);
    else mounted.delete(id);
    listener(new Map([...mounted].map(([unit, { status }]) => [unit, status])));
  }
  function change(op, model) {
    const { promise, resolve } = Promise.withResolvers();
    reports.set(model, resolve);
    if (op === 'insert') fire('CityModels', op, model, true, true, true);
    else fire('CityModels', op, model);
    return promise;
  }
  async function insert(id) {
    mark(id, { status: 'adding' });
    let model;
    try {
      model = await upload(id);
      const inserted = (await change('insert', model)) === 'ready';
      mark(id, { status: inserted ? 'live' : 'failed', model });
    } catch {
      mark(id, { status: 'failed' });
    }
  }
  async function sync() {
    if (running) return;
    running = true;
    while (!ready()) await wait(250);
    for (;;) {
      const gone = [...mounted.keys()].find((id) => !wanted.includes(id));
      const next = wanted.find((id) => !mounted.has(id));
      if (gone) {
        const { model } = mounted.get(gone);
        if (model) await change('remove', model);
        mark(gone);
      } else if (next) await insert(next);
      else break;
    }
    running = false;
  }
  return {
    show(units) {
      wanted = units.map(({ id }) => id);
      return sync();
    },
    retry(id) {
      mark(id);
      return sync();
    },
    listen(update) {
      listener = update;
    },
    read(lines) {
      for (const line of lines) {
        const [, model, state] = line.match(/^server Output CITY_MODEL (\d+) (\w+)/) || [];
        reports.get(Number(model))?.(state);
        reports.delete(Number(model));
      }
    },
  };
}

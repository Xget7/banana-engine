const statuses = ['ready', 'working', 'waiting', 'stub'];
const text = (value) => typeof value === 'string' && !!value.trim();
const list = (value, valid) => Array.isArray(value) && value.every((item) => item && valid(item));

const local = (url) => /^\/(?![/\\])/.test(url);
const offer = ({ id, name, picture }) => text(id) && text(name) && local(picture);
function clarification(item) {
  if (!text(item?.id)) return false;
  if (item.candidates) return list(item.candidates, ({ path }) => text(path));
  return (
    text(item.question) &&
    list(item.options, text) &&
    (item.models === undefined || list(item.models, offer))
  );
}

const example = (line) => line.startsWith('* ');
export const questions = (value) =>
  value
    .split(/\n{2,}/)
    .map((block) => {
      const lines = block.split('\n').filter((line) => line.trim());
      return {
        text: lines.filter((line) => !example(line)).join('\n'),
        options: lines.filter(example).map((line) => line.slice(2).trim()),
      };
    })
    .filter(({ text }) => text);

const photo = ({ url, width, height }) => local(url) && width > 0 && height > 0;
const numbers = (value, count) =>
  value === undefined || (value?.length === count && value.every(Number.isFinite));
export const validPhotos = (photos) => photos === undefined || list(photos, photo);
export const validReview = ({ title, steps, photos, center, size, remaining, placeholders }) =>
  (placeholders === undefined || count(placeholders)) &&
  (remaining === undefined || count(remaining)) &&
  (title === undefined || text(title)) &&
  (steps === undefined || list(steps, text)) &&
  validPhotos(photos) &&
  numbers(center, 3) &&
  numbers(size, 2);

const count = (value) => Number.isSafeInteger(value) && value >= 0;
export const validStuck = (builds) =>
  builds === undefined ||
  list(
    builds,
    ({ job, reason, done, total }) => text(job) && text(reason) && count(done) && count(total),
  );

export const validGame = (game) =>
  [game?.idea, game?.loop, game?.rules, game?.world].every(
    (part) => part === undefined || text(part),
  ) &&
  list(game?.choices, text) &&
  list(
    game.things,
    ({ name, about, state }) =>
      text(name) &&
      (about === undefined || text(about)) &&
      ['live', 'ready', 'building', 'stuck', 'planned'].includes(state),
  );

export const validRoster = (roster) =>
  Number.isSafeInteger(roster?.version) &&
  text(roster.phase) &&
  list(
    roster.agents,
    ({ role, label, state, turn }) =>
      text(role) && text(label) && text(state) && (turn === undefined || text(turn)),
  ) &&
  (roster.handoffs === undefined ||
    list(
      roster.handoffs,
      ({ turn, role, tasks, detail, mapFirst }) =>
        text(turn) &&
        (role === 'planner'
          ? count(tasks) && (mapFirst === undefined || typeof mapFirst === 'boolean')
          : ['interviewer', 'designer'].includes(role) && text(detail)),
    ));

export function validHud(hud) {
  const pending = hud?.omnibox?.pendingClarification;
  return (
    text(hud?.omnibox?.placeholder) &&
    [hud.omnibox.images, hud.omnibox.targets].every(
      (most) => most === undefined || (Number.isSafeInteger(most) && most > 0),
    ) &&
    (hud.omnibox.spots === undefined || typeof hud.omnibox.spots === 'boolean') &&
    (hud.omnibox.specialists === undefined ||
      list(hud.omnibox.specialists, ({ role, label }) => text(role) && text(label))) &&
    (hud.roster === undefined || validRoster(hud.roster)) &&
    (hud.model === undefined || (text(hud.model.id) && text(hud.model.label))) &&
    list(
      hud.robots,
      ({ role, label, status }) => text(role) && text(label) && statuses.includes(status),
    ) &&
    list(
      hud.todo,
      ({ kind, goal, role, label, id }) =>
        text(goal) && (kind === 'capability' ? text(role) && text(label) : text(id)),
    ) &&
    (pending === undefined || clarification(pending))
  );
}

export const targetName = (path) =>
  path
    .slice(path.lastIndexOf('/') + 1)
    .replace(/^[A-Z][0-9a-f]{6,}_/, '')
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2');

export const shortLabel = (label) => label.replace(/ Specialist$/, '');

export function recipient({ specialists = [], chosen, replying, asker, editing }) {
  if (editing) return { kind: 'revision', label: 'Editing ' + editing };
  if (replying) return { kind: 'question', label: 'Replying' + (asker ? ' to ' + asker : '') };
  const found = specialists.find(({ role }) => role === chosen);
  return found
    ? { kind: 'specialist', role: found.role, label: shortLabel(found.label) }
    : { kind: 'auto', label: 'Auto' };
}

export function mention(text, caret) {
  const found = /(?:^|\s)@([\p{L}\p{N}_-]*)$/u.exec(text.slice(0, caret));
  if (!found) return null;
  const query = found[1];
  const start = caret - query.length - 1;
  return { query, start, rest: text.slice(0, start) + text.slice(caret).trimStart() };
}

export const matching = (specialists, query) =>
  specialists.filter(({ role, label }) =>
    [role, ...label.split(/\s+/)].some((word) =>
      word.toLowerCase().startsWith(query.toLowerCase()),
    ),
  );

const notes = {
  stop: 'Stopped',
  stopped: 'Stopped',
  reject: 'Discarded',
  undone: 'Undone',
  unchanged: 'Nothing to undo',
  superseded: 'Replaced by a newer message',
};
export function describe(outcome) {
  const { kind } = outcome ?? {};
  if (Object.hasOwn(notes, kind ?? '')) return { note: notes[kind] };
  switch (kind) {
    case 'clarify':
      return {
        question: outcome.id,
        reply: outcome.question,
        ...(outcome.askedBy && { asker: outcome.askedBy }),
      };
    case 'point':
      return { question: outcome.id, reply: 'Which one?' };
    case 'brief':
      return {
        reply: outcome.brief.summary,
        brief: outcome.brief.summary,
        ...(outcome.askedBy && { asker: outcome.askedBy }),
      };
    case 'deferred':
      return { queued: outcome.deferred };
    case 'preview':
      return {
        build: { job: outcome.job, role: outcome.builders[0] },
        queued: outcome.deferred,
      };
    case 'failed':
      return { failure: outcome.reason };
    default:
      throw Error('Invalid reply');
  }
}

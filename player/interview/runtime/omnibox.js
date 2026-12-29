import {
  describe,
  matching,
  mention,
  questions,
  recipient,
  shortLabel,
  targetName,
} from '../service/omnibox.js';
import { command } from '../service/turn.js';

export { matching, mention, questions, recipient, shortLabel, targetName };

const resting = ['idle', 'review', 'waiting_for_user'];
export const moving = (roster) => !!roster && !resting.includes(roster.phase);

export async function correct({ id, job, message }) {
  const outcome = await command({ action: 'revise', id, job, message });
  return { kind: outcome?.kind, ...describe(outcome) };
}

export async function continueBuild(job) {
  const outcome = await command({ action: 'retry', job });
  return { kind: outcome?.kind, ...describe(outcome) };
}

export async function dismissQuestion(id) {
  const outcome = await command({ action: 'dismiss', id });
  if (outcome?.kind !== 'dismissed' || outcome.id !== id) throw Error('Invalid reply');
}

async function placement() {
  if (typeof document === 'undefined') return;
  const detail = {};
  document.dispatchEvent(new CustomEvent('banana-placement', { detail }));
  return detail.result;
}

export async function prompt({
  id,
  message,
  chip,
  targets = [],
  spot,
  images,
  model,
  offer,
  replyTo,
  specialist,
}) {
  const one = targets.length < 2;
  const control = /^(stop|undo|reject|deshacer|parar)$/i.test(message);
  const locate = model || (!targets.length && chip !== 'game-ui' && !control);
  const { player, occupied } = (locate && (await placement())) || {};
  const outcome = await command({
    action: 'omnibox',
    id,
    message,
    chip,
    target: one ? targets[0] : undefined,
    targets: one ? undefined : targets,
    spot,
    images,
    model,
    offer,
    replyTo,
    specialist: control || model || offer || replyTo ? undefined : specialist,
    player,
    occupied,
  });
  return { kind: outcome?.kind, ...describe(outcome) };
}

function tell(type, detail) {
  document.getElementById('planner')?.dispatchEvent(new CustomEvent(type, { detail }));
}
export const aimAtObjects = (on) => tell('banana-select', on);
export const markObjects = (ids) => tell('banana-marks', ids);

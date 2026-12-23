import { describe, questions, targetName } from '../service/omnibox.js';
import { command } from '../service/turn.js';

export { questions, targetName };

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

export async function prompt({ id, message, chip, targets = [], spot, images, model }) {
  const one = targets.length < 2;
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
  });
  return { kind: outcome?.kind, ...describe(outcome) };
}

function tell(type, detail) {
  document.getElementById('planner')?.dispatchEvent(new CustomEvent(type, { detail }));
}
export const aimAtObjects = (on) => tell('banana-select', on);
export const markObjects = (ids) => tell('banana-marks', ids);

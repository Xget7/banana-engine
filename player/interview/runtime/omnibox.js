import { describe, targetName } from '../service/omnibox.js';
import { command } from '../service/turn.js';

export { targetName };
export const moving = ({ status }) => status === 'working' || status === 'waiting';

export async function prompt({ id, message, chip, target, images }) {
  const outcome = await command({ action: 'omnibox', id, message, chip, target, images });
  return { kind: outcome?.kind, ...describe(outcome) };
}

export function aimAtObjects(on) {
  document
    .getElementById('planner')
    ?.dispatchEvent(new CustomEvent('banana-select', { detail: on }));
}

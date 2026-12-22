import { board } from './types.js';
export const key = 'waypoint.clearview.tickets.v1';

export function initialBoard() {
  return board({ tickets: [], next: 1 });
}
export { board };

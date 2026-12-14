import { board } from './types.js';
export const key = 'waypoint.clearview.tickets.v1';

function examples() {
  const rows = [
    [
      24,
      0,
      'Plant a wishing tree',
      'Alma',
      'tree',
      'Give the town square a shady spot for making wishes.',
    ],
    [23, 0, 'Make a picnic stop', 'Reef', 'bench', 'Add a bench where friends can meet.'],
    [
      21,
      1,
      'Light up the moonwalk',
      'Pip',
      'path',
      'Make a path that players can follow after dark.',
      ['Lay the tiles', 'Add lights', 'Walk the path'],
      1,
    ],
    [
      19,
      2,
      'Test the park lights',
      'Alma',
      'lights',
      'Can you see the whole path from the playground?',
    ],
    [17, 3, 'Build a cozy reading nook', 'Reef', 'bench', 'Put a bench under a tree.'],
    [16, 3, 'Grow a tiny forest', 'Pip', 'tree', 'Plant the first tree by the welcome sign.'],
  ];
  return rows.map(([number, status, title, owner, kind, description, steps = [], done = 0]) => ({
    id: 'CV-' + number,
    status,
    title,
    owner,
    kind,
    description,
    tag: 'World',
    priority: 1,
    comments: [],
    example: true,
    checks: steps.map((text, i) => ({ text, done: i < done })),
  }));
}
export function initialBoard() {
  return board({ tickets: examples(), next: 25, showExamples: true });
}
export { board };

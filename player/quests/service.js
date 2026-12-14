import { changedBoard, initialBoard, readBoard, writeBoard } from './repo.js';

export { changedBoard, initialBoard, readBoard, writeBoard };
export function mergeTickets(store, live) {
  const linked = new Set(live.map((t) => t.id));
  const saved = new Map(store.tickets.map((t) => [t.id, t]));
  return [
    ...live.map((t) => ({ ...t, title: saved.get(t.id)?.title || t.title })),
    ...store.tickets.filter((t) => !linked.has(t.id) && (store.showExamples || !t.example)),
  ];
}
// The simulation owns in-flight progress. Only the outcome outlives a scene.
export function saveOutcome(job, owner) {
  if (!job.quest || !['kept', 'removed'].includes(job.status)) return;
  const store = readBoard();
  const quest = store?.tickets.find((t) => t.id === job.quest);
  if (!quest) return;
  Object.assign(quest, { status: job.status === 'kept' ? 3 : 0, owner, kind: job.kind });
  writeBoard(store);
}

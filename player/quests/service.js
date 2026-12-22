import { changedBoard, initialBoard, readBoard, writeBoard } from './repo.js';

export { changedBoard, initialBoard, readBoard, writeBoard };
export function mergeTickets(store, live) {
  return [...live, ...store.tickets];
}

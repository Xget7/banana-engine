import { board, initialBoard, key } from './config.js';

export { initialBoard };
export function readBoard() {
  const saved = localStorage.getItem(key);
  return saved === null ? null : board(JSON.parse(saved));
}
export function writeBoard(store) {
  localStorage.setItem(key, JSON.stringify(board(store)));
}
export function changedBoard(event) {
  return event.key === key;
}

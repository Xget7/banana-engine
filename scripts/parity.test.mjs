import assert from 'node:assert/strict';
import test from 'node:test';
import { blocks, closest, engineRows, size } from './parity.mjs';

test('a changed, a missing and an extra row each count once', () => {
  const cases = [
    [['a', 'b', 'c'], ['a', 'b', 'c'], 0],
    [['a', 'b', 'c'], ['a', 'x', 'c'], 1],
    [['a', 'b', 'c'], ['a', 'c'], 1],
    [['a', 'c'], ['a', 'b', 'c'], 1],
    [['a', 'b'], [], 2],
    [['a', 'b', 'c', 'd'], ['x', 'b', 'c', 'y', 'z'], 3],
  ];
  for (const [studio, engine, different] of cases)
    assert.equal(size(blocks(studio, engine)), different, `${studio} and ${engine}`);
});

test('a row that only one Studio session gave is no difference', () => {
  const captures = [
    ['speed 1.0', 'end'],
    ['speed 1.1', 'end'],
  ];
  assert.equal(size(closest(captures, ['speed 1.1', 'end'])), 0);
  assert.equal(size(closest(captures, ['speed 1.2', 'end'])), 1);
});

test('an engine trace names scripts and lines as Studio does', () => {
  assert.deepEqual(engineRows('-- engine\nConformance:8: nil\nPlayers.Player1.PlayerScripts.x\n'), [
    'BananaParity:7: nil',
    'Players.<player>.PlayerScripts.x',
  ]);
});

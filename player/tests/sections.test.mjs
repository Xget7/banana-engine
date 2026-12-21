import assert from 'node:assert/strict';
import test from 'node:test';
import { revise, sections } from '../interview/runtime/sections.js';

const farm =
  'Players play solo. They start with zero coins, sell each carrot for five coins and spend twenty coins on their first sprinkler.';

function row(brief, label) {
  return sections(brief).rows.find((item) => item.label === label);
}

test('an amount edit changes only the selected rule and recalculates sales', () => {
  const { rows, progression } = sections(farm);
  assert.deepEqual(
    rows.map((item) => item.text),
    [
      'Players play solo.',
      'They start with zero coins',
      'sell each carrot for five coins',
      'spend twenty coins on their first sprinkler.',
    ],
  );
  assert.equal(progression, '4 sales');
  const reward = row(farm, 'Rewards');
  const edited = revise(farm, reward.id, 'Make that four coins');
  assert.deepEqual(edited, {
    brief: farm.replace('five', 'four'),
    text: 'sell each carrot for four coins',
  });
  assert.equal(sections(edited.brief).progression, '5 sales');
  assert.equal(sections(farm.replace('twenty coins', 'twenty')).progression, '4 sales');
});

test('prices, balance and reward use whole sales and the same currency', () => {
  const game = 'Start with 3 gems. Each fish sells for 4 gems. The first boat costs 12 gems.';
  assert.equal(sections(game).progression, '3 sales');
  const cheaper = revise(game, row(game, 'First purchase').id, 'Make it 7 gems.');
  assert.equal(sections(cheaper.brief).progression, '1 sale');
  assert.equal(
    sections(revise(game, row(game, 'Starting balance').id, '12 gems').brief).progression,
    '0 sales',
  );
});

test('one sentence can imply the purchase currency from the balance and sale', () => {
  const game =
    'A solo farm game where players start with zero coins, sell each carrot for five coins and spend twenty on their first sprinkler.';
  assert.equal(sections(game).progression, '4 sales');
  const result = revise(game, row(game, 'Rewards').id, 'Make that four coins');
  assert.equal(result.brief, game.replace('five', 'four'));
  assert.equal(sections(result.brief).progression, '5 sales');
});

test('Spanish clauses, accents, punctuation and spacing survive an edit', () => {
  const game =
    'Juegas solo.\nEmpiezas con cero monedas,  vendes cada flor por cinco monedas y gastas veinte monedas en tu primera regadera.';
  assert.equal(sections(game).progression, '4 ventas');
  const result = revise(game, row(game, 'Rewards').id, 'Que sean 4 monedas');
  assert.equal(result.brief, game.replace('cinco', '4'));
  assert.equal(sections(result.brief).progression, '5 ventas');
});

test('short sale rules work with digits and an explicit first purchase', () => {
  for (const brief of [
    'A solo game where players start with 0 coins, sell flowers for 4 coins each, and buy their first shovel for 18 coins.',
    'Starting balance: 0 coins, 4 coins per fish sold, first boat costs 18 coins.',
    'Start with 0 coins. Each sale gives 4 coins. Your first upgrade costs 18 coins.',
  ]) {
    assert.equal(sections(brief).progression, '5 sales', brief);
    assert.equal(
      sections(revise(brief, row(brief, 'Rewards').id, 'Make that 6 coins').brief).progression,
      '3 sales',
    );
  }
});

test('conditions stay with the decision they qualify and block unconditional calculations', () => {
  const game =
    'Start with 0 coins. On Tuesdays, sell each apple for 3 coins. The first cart costs 12 coins.';
  assert.equal(sections(game).progression, null);
  assert.equal(row(game, 'Rewards').text, 'On Tuesdays, sell each apple for 3 coins.');
  assert.equal(
    revise(game, row(game, 'Rewards').id, 'Make that one coin').brief,
    game.replace('3 coins', 'one coin'),
  );
});

test('an inline replacement preserves the neighboring actions and removes a redundant period', () => {
  const game = 'Players race down a canyon, collect stars and battle a dragon.';
  const { rows } = sections(game);
  assert.equal(rows[1].text, 'collect stars');
  const result = revise(game, rows[1].id, 'collect keys.');
  assert.equal(result.brief, game.replace('stars', 'keys'));
  assert.equal(result.text, 'collect keys');
});

test('duplicate decisions remain individually addressable, including literal replacement text', () => {
  const game = 'No boosts in ranked. Race to the gate! Race to the gate!\nMaybe a duel after dark.';
  const { rows, progression } = sections(game);
  assert.equal(progression, null);
  assert.equal(new Set(rows.map(({ id }) => id)).size, 4);
  const result = revise(game, rows[2].id, 'Battle for the $& trophy');
  assert.equal(
    result.brief,
    'No boosts in ranked. Race to the gate! Battle for the $& trophy!\nMaybe a duel after dark.',
  );
  assert.equal(result.text, 'Battle for the $& trophy!');
});

test('no projected sales for missing, conflicting, contingent or incomplete terms', () => {
  for (const game of [
    farm.replace('zero coins', 'tools'),
    farm.replace('each carrot', 'carrots'),
    farm.replace('five coins', 'five gems'),
    farm.replace('five coins', 'zero coins'),
    farm.replace('sell', 'might sell'),
    farm.replace('five coins', 'five coins at night'),
    farm.replace('first', 'last'),
    farm.replace('five', '2.5'),
    farm.replace('five', '-5'),
    farm.replace('five', '4 or 5'),
    `${farm} Each berry sells for 7 coins.`,
  ])
    assert.equal(sections(game).progression, null, game);
});

test('invalid or ambiguous numeric requests never replace a sentence', () => {
  const { id, text } = row(farm, 'Rewards');
  for (const input of [
    '',
    null,
    text,
    'Make that 5 coins',
    'Make that four gems',
    'Make that 2.5 coins',
    'Make that -1 coin',
    '-1 coin',
    '2.5 coins',
    '4 or 5 coins',
    'Make that four or six coins',
    'Make that 4 coins and add a bonus',
    'Make that 9007199254740992 coins',
    'x'.repeat(2000),
  ])
    assert.ok(revise(farm, id, input).error, input);
  const game = 'Each apple sells for 5 coins or 6 coins on Fridays.';
  assert.ok(revise(game, row(game, 'Rewards').id, 'Make that 3 coins').error);
  assert.ok(revise(farm, 'missing', 'A new rule.').error);
  assert.ok(revise(farm, row(farm, 'Players').id, 'Make that 3 coins').error);
  assert.deepEqual(sections(null), { rows: [], progression: null });
});

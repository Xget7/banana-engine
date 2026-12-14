// Run from the player installation, alongside its existing tab harness.

import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';
import { world } from '../server/world.mjs';

const tab = await openTab({ env: { ADDON: '../player', WORLD: world } });
const { read, until } = tab;
const click = (selector) =>
  read('document.querySelector(' + JSON.stringify('#planner ' + selector) + ').click()');
try {
  console.log('First frame', await tab.firstFrame());
  await until(
    'document.querySelector("#planner .count")?.textContent.includes("1 of 2")',
    'Pip ready',
  );
  await click('[data-do=select]');
  await click('[data-do=remove]');
  await until('document.querySelectorAll("#planner .roster .idle").length===2', 'free workers');
  await click('.ai');
  await read(
    'document.querySelector("#planner input").value="necesito un lugar para sentarme y un árbol";document.querySelector("#planner form").requestSubmit()',
  );
  await until('!document.querySelector("#planner .go").disabled', 'inference', 65000);
  console.log(await read('document.querySelector("#planner").innerText.slice(-350)'));
  await until(
    'document.querySelector("#planner .count")?.textContent.includes("2 of 2")',
    'both assigned',
    5000,
  );
  assert.deepEqual(
    await read('Array.from(document.querySelectorAll("#planner .roster b"),x=>x.textContent)'),
    ['Park bench', 'Potted tree'],
  );
  await until(
    'document.querySelector("#planner footer small").textContent.includes("ms")',
    'ledger',
  );
  await until(
    'document.querySelectorAll("#planner .roster .review").length===2',
    'both ready',
    60000,
  );
  await until('document.querySelectorAll("#agent-steps .done").length===3', 'agent summaries');
  await click('.agent-feed button');
  assert(await read('document.querySelector("#agent-steps").innerText.includes("Potted tree")'));
  await tab.keep('crew-activity');
  await click('.ai');
  assert.deepEqual(tab.complaints, []);
  console.log('PASS Pixel → Pip + Bubbles → review, live ledger');
} finally {
  await tab.close();
}

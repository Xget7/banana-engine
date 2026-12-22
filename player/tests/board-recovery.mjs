import assert from 'node:assert/strict';
import { openTab, wait } from '../../web/tab.mjs';
import { key } from '../quests/config.js';

const tab = await openTab({ pagePath: 'tickets', env: { ADDON: '../player' } });
try {
  await tab.until('document.querySelectorAll("section .empty").length === 4', 'empty board', 5000);
  assert.equal(await tab.read('document.querySelectorAll("article").length'), 0);
  const corrupt = JSON.stringify({ next: 25, tickets: [null] });
  const storageKey = JSON.stringify(key);
  await wait(700);
  await tab.read('localStorage.setItem(' + storageKey + ',' + JSON.stringify(corrupt) + ')');
  await tab.send('Page.reload');
  await tab.until(
    "performance.getEntriesByType('navigation')[0].type==='reload' && document.readyState==='complete'",
    'reloaded saved board',
    5000,
  );
  await wait(1300);
  assert.deepEqual(tab.complaints, []);
  assert.match(
    await tab.read("document.querySelector('#notice').innerText"),
    /Could not read local tickets/,
  );
  assert.equal(await tab.read('localStorage.getItem(' + storageKey + ')'), corrupt);
  assert.equal(await tab.read('document.querySelectorAll("article").length'), 0);
  await tab.read("document.querySelector('#new').click()");
  await tab.until('document.querySelector("dialog[open] input.name")', 'working editor', 2500);
  await wait(800);
  console.log(
    'PASS invalid saved quest, visible warning, original data preserved on load and usable editor',
  );
} finally {
  await tab.close();
}

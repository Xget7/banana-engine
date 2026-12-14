// Validate the opt-in field report with a real gameplay session and Chrome download.
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { openTab, wait } from '../../tab.mjs';

const tab = await openTab({
  focused: true,
  query: 'play&benchmark',
  env: { ADDON: '../player', WORLD: resolve('../fixtures/clearview.rbxl'), RELAY_REPLAY: '1' },
  early: [
    `
    window.sentReports=0;
    const original=fetch;
    window.fetch=function(path,...rest){
      if(path==='/perf') window.sentReports++;
      return original.call(this,path,...rest);
    };
  `,
  ],
});
const downloadPath = mkdtempSync(resolve(tmpdir(), 'banana-field-'));
try {
  await tab.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath });
  await tab.firstFrame();
  await tab.playable();
  await tab.until(
    'document.querySelector("#gameplay-benchmark")?.textContent.includes("Measuring")',
    'measurement',
  );
  await tab.until('document.querySelector("#gameplay-benchmark:not(:disabled)")', 'report', 50000);
  await tab.read('document.querySelector("#gameplay-benchmark").click()');
  const file = resolve(downloadPath, 'banana-performance.json');
  for (let i = 0; i < 50 && !existsSync(file); i++) await wait(100);
  const report = JSON.parse(readFileSync(file, 'utf8'));
  assert.equal(await tab.read('window.sentReports'), 0);
  assert(report.durationMs >= 15000 && report.fps > 0 && report.simulationHz > 0);
  assert(report.samples >= 1 && report.parts > 0 && report.sceneSize);
  assert.equal(report.sharp, false);
  assert.deepEqual(tab.complaints, []);
  console.log(report);
} finally {
  await tab.close();
  rmSync(downloadPath, { recursive: true, force: true });
}

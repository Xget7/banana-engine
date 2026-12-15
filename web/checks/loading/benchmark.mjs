// Validate the opt-in field report with a real gameplay session and Chrome download.
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { openTab, wait } from '../../tab.mjs';

const native = process.env.NATIVE_RESOLUTION === '1';
const tab = await openTab({
  focused: true,
  // Emulation alone can leave ResizeObserver's physical content box at 1x.
  deviceScaleFactor: native ? 2 : undefined,
  query: 'play&benchmark' + (native ? '&nativeResolution' : ''),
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
  if (native)
    await tab.send('Emulation.setDeviceMetricsOverride', {
      width: 640,
      height: 406,
      deviceScaleFactor: 2,
      mobile: false,
    });
  await tab.firstFrame();
  if (native) {
    assert.equal(await tab.read('devicePixelRatio'), 2);
    assert.equal(await tab.read('document.querySelector("canvas").width'), 1280);
  }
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
  assert.equal(report.nativeResolution, native);
  assert(report.within60Hz >= 0 && report.within60Hz <= report.frames);
  if (native) {
    assert.equal(report.dimensions, '1280x812');
    assert.equal(report.sceneSize, report.dimensions);
    assert.equal(report.nativeFrames, report.frames);
    assert.equal(report.renderScale, 1);
    assert.equal(report.adapterSource, 'device');
  }
  assert.deepEqual(tab.complaints, []);
  console.log(report);
} finally {
  await tab.close();
  rmSync(downloadPath, { recursive: true, force: true });
}

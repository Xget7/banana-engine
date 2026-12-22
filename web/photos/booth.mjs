import { rm } from 'node:fs/promises';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { openTab } from '../tab.mjs';

const width = 1280;
const height = 720;
const folder = process.argv[2];
const flags = [
  '--mute-audio',
  '--disable-extensions',
  '--disable-component-update',
  '--disable-features=MacAppCodeSignClone',
  '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
];

async function shoot({ place, model, shots }) {
  const tab = await openTab({
    query: 'play&nativeResolution&sharp&overlap=off&workers=off',
    env: {
      ADDON: fileURLToPath(new URL('.', import.meta.url)),
      WORLD: place,
      PHOTO_SHOTS: JSON.stringify(shots),
      ...(model && { PHOTO_MODEL: model }),
    },
    focused: true,
    profiles: folder,
    node: ['--report-directory=' + folder],
    flags,
  });
  try {
    await tab.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
    for (let taken = 0; taken < shots.length; await wait(20)) {
      const { ready, failure } =
        (await tab.read(
          '({ready:window.photo?.ready,failure:window.photo?.failure||window.rookLoad?.error})',
        )) || {};
      if (failure) throw Error(failure);
      if (ready === undefined) continue;
      const { data } = await tab.send('Page.captureScreenshot', {
        format: 'png',
        clip: { x: 0, y: 0, width, height, scale: 0.5 },
      });
      process.send({ photo: { png: Buffer.from(data, 'base64'), at: ready } });
      await tab.read('window.photo.resume()');
      taken++;
    }
  } finally {
    await tab.close();
  }
}

async function orphaned() {
  process.on('SIGTERM', () => {});
  process.kill(0, 'SIGTERM');
  await wait(1000);
  await rm(folder, { recursive: true, force: true, maxRetries: 5 });
  process.kill(0, 'SIGKILL');
}

process.once('disconnect', orphaned);
process.once('message', (order) => {
  shoot(order)
    .then(
      () => ({ done: true }),
      (error) => ({ failure: error.message }),
    )
    .then((result) => process.connected && process.send(result));
});

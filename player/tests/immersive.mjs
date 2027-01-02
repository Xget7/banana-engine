import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';

const tab = await openTab({
  focused: true,
  env: { ADDON: '../player', WORLD: 'baseplate.rbxlx', RELAY_REPLAY: '1' },
  early: [
    `
    window.gameInputs=[];
    document.addEventListener('fullscreenerror',()=>{window.denied=true});
    const connect=AudioWorkletNode.prototype.connect;
    AudioWorkletNode.prototype.connect=function(output,...args) {
      window.gameOutput=output;
      return connect.call(this,output,...args);
    };
    const post=Worker.prototype.postMessage;
    Worker.prototype.postMessage=function(data,...args) {
      if (document.body?.classList.contains('immersive')) {
        if (data?.key || data?.button) gameInputs.push([data.key ?? data.button,data.down]);
        if (data?.fire?.event === 'CityItems') gameInputs.push(data.fire.args);
      }
      return post.call(this,data,...args);
    };
  `,
  ],
});
const { read, send } = tab;
const key = async (code, k, number) => {
  for (const type of ['keyDown', 'keyUp'])
    await send('Input.dispatchKeyEvent', { type, code, key: k, windowsVirtualKeyCode: number });
};
const mouse = (type, x, y, buttons) =>
  send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons, clickCount: 1 });
try {
  await tab.playable();
  const press = async (selector) => {
    const [x, y] = await read(`(() => {
      const box=document.querySelector('${selector}').getBoundingClientRect();
      return [box.left+box.width/2,box.top+box.height/2];
    })()`);
    await mouse('mousePressed', x, y, 1);
    await mouse('mouseReleased', x, y, 0);
  };
  await press('#planner .sound');
  assert.equal(await read('gameOutput.gain?.value'), 0, 'speaker cuts game audio');
  await press('#planner .sound');
  assert.equal(await read('gameOutput.gain.value'), 1);
  await press('#planner .hide-editor');
  await tab.until(
    '!!document.fullscreenElement || !document.fullscreenEnabled || window.denied',
    'fullscreen',
    3000,
  );
  console.log('native fullscreen', await read('!!document.fullscreenElement'));
  await tab.keep('editor-fullscreen');
  await press('#planner .show-editor');
  await tab.until(
    '!document.fullscreenElement && document.querySelector("#planner aside").checkVisibility()',
    'return to editor',
    3000,
  );
  await key('F8', 'F8', 119);
  const center = await read('innerWidth / 2');
  await mouse('mousePressed', center, 6, 1);
  await mouse('mouseReleased', center, 6, 0);
  const keys = [
    ['KeyQ', 'q', 81],
    ['KeyM', 'm', 77],
    ['KeyE', 'e', 69],
    ['F2', 'F2', 113],
    ['Escape', 'Escape', 27],
  ];
  for (const args of keys) await key(...args);
  assert.deepEqual(
    await read('window.gameInputs'),
    [1, ...keys.map(([code]) => code)].flatMap((code) => [
      [code, true],
      [code, false],
    ]),
  );
  assert(await read('document.body.classList.contains("immersive")'));
  await key('F8', 'F8', 119);
  assert(
    await read(
      '!document.body.classList.contains("immersive") && document.querySelector("#perf").hidden',
    ),
  );
  console.log('PASS immersive mouse and keyboard input');
} finally {
  await tab.close();
}

import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';

// Keep the canvas at double resolution. Only the game's coordinate system
// changes between the two contracts. Capture the ray sent to the camera.
const tab = await openTab({
  early: ["sessionStorage.setItem('banana.game-brief.v1','A shared park')"],
  env: { ADDON: '../player' },
});
const { send, read, until } = tab;
try {
  await send('Emulation.setDeviceMetricsOverride', {
    width: 1200,
    height: 840,
    deviceScaleFactor: 2,
    mobile: false,
  });
  for (const legacy of [false, true]) {
    // Start with a same-origin document that has no renderer or game running.
    await send('Page.navigate', { url: tab.origin + '/tickets?legacy=' + legacy });
    await until(
      'document.querySelector("#results article") && location.search==="?legacy=' + legacy + '"',
      'test document',
    );
    const { exceptionDetails } = await send('Runtime.evaluate', {
      awaitPromise: true,
      expression: `(async()=>{
   document.body.replaceChildren();
   document.querySelectorAll('link[rel=stylesheet]').forEach(e=>e.remove());
   for(const href of ['/design.css','/planner.css']){
     const link=document.createElement('link');
     link.rel='stylesheet';link.href=href;
     await new Promise((resolve,reject)=>{link.onload=resolve;link.onerror=reject;document.head.append(link)});
   }
   const canvas=document.createElement('canvas');
   document.body.append(canvas);
   canvas.style.cssText='position:fixed;left:20px;top:15px;z-index:100;width:1000px;height:700px';
   canvas.width=2000;canvas.height=1400;
   const {attach}=await import('/planner.js');
   window.scripts=[];
   window.api=attach({canvas,ready:()=>true,user:${legacy ? "'123'" : "'test_PLAYER'"},
    viewport:${legacy} ? undefined : ()=>[canvas.clientWidth,canvas.clientHeight],
    worker:{postMessage:({script})=>scripts.push(script)},
    fire:()=>{}});
   api.read(['client Output CITY_PLAYER 789 AnotherPlayer','client Output CITY_PLAYER 123 <b>bad</b>']);
   if (document.querySelector('#planner .profile')) throw Error('Unrelated profile accepted');
   api.read(['client Output CITY_PLAYER 123 Test_Player']);
   api.read(['server Output CITY_PLAN {"ready":true,"paused":false}','server Output CITY_PLAN {"id":1,"kind":"bench","status":"review","step":4}']);
  })()`,
    });
    assert(!exceptionDetails, exceptionDetails?.exception?.description);
    await until(
      'document.querySelector("#planner .profile b")?.textContent==="Test_Player"',
      'selected player',
    );
    await until(
      'document.querySelector("#planner .avatar")?.textContent==="T"',
      'portrait fallback',
    );
    assert.equal(await read('devicePixelRatio'), 2);
    const factor = legacy ? 2 : 1;
    for (const [width, height] of [
      [1000, 700],
      [860, 620],
    ]) {
      await read(`{
    const c=document.querySelector("canvas");
    c.width=${2 * width};c.height=${2 * height};
    c.style.width="${width}px";c.style.height="${height}px";
   }`);
      const x = width / 2,
        y = height / 2;
      await read("document.querySelector('[data-do=select]').click()");
      assert(await read('!!document.querySelector(".task:not([hidden]) [data-do=accept]")'));
      await read("document.querySelector('[data-do=point]').click();scripts.length=0");
      for (const type of ['mousePressed', 'mouseReleased'])
        await send('Input.dispatchMouseEvent', {
          type,
          x: 20 + x + 32,
          y: 15 + y + 25,
          button: 'left',
          clickCount: 1,
        });
      await until('scripts.some(s=>s.includes("ViewportPointToRay"))', 'ray sent');
      const script = await read('scripts.find(s=>s.includes("ViewportPointToRay"))');
      assert(
        script.includes('ViewportPointToRay(' + (x + 32) * factor + ',' + (y + 25) * factor + ')'),
        script,
      );
      await read("document.querySelector('[data-do=clear]').click()");
      console.log('PASS', legacy ? 'canvas fallback' : 'game viewport', width, height);
    }
  }
} finally {
  await tab.close();
}

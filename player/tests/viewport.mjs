import assert from 'node:assert/strict';
import { openTab } from '../../web/tab.mjs';

// Keep the canvas at double resolution. Only the game's coordinate system
// changes between the two contracts. Exercise the real planner with a fixed
// crew position and capture the ray it sends to the camera.
const tab = await openTab({ env: { ADDON: '../player' } });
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
   window.api=attach({canvas,ready:()=>true,
    viewport:${legacy} ? undefined : ()=>[canvas.clientWidth,canvas.clientHeight],
    worker:{postMessage:({script})=>scripts.push(script)},
    fire:()=>{}});
   api.read(['server Output CITY_PLAN {"ready":true,"paused":false}','server Output CITY_PLAN {"id":1,"kind":"bench","status":"review","step":4,"worker":1}']);
  })()`,
    });
    assert(!exceptionDetails, exceptionDetails?.exception?.description);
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
      await read(
        `api.read(["client Output CITY_ANCHOR 1 ${x * factor} ${y * factor} ${(y + 100) * factor} ${(y - 30) * factor}"]);document.querySelector('[data-do=select]').click()`,
      );
      const info = 'document.querySelector(".overhead:not([hidden])")';
      const card = await read('({...' + info + '.dataset})');
      assert.equal(Number(card.headX), 20 + x);
      assert.equal(Number(card.headY), 15 + y);
      assert.equal(card.owner, 'Pip');
      assert.equal(await read(info + '.offsetWidth'), 288);
      assert.equal(await read(info + '.offsetLeft'), 20 + x - 144);
      assert(await read('document.querySelector(".task").hidden'));
      await read('api.read(["client Output CITY_ANCHOR 1 -"])');
      assert(
        await read(
          'document.querySelector(".task").hidden && !document.querySelector(".overhead:not([hidden])")',
        ),
        'occluded plans stay off the sidebar',
      );
      await read(
        `api.read(["client Output CITY_ANCHOR 1 ${x * factor} ${y * factor} ${(y + 100) * factor} ${(y - 30) * factor}"])`,
      );
      assert(await read('!!document.querySelector(".overhead:not([hidden])")'));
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
      assert.equal(await read('document.querySelector(".nameplate.ready").offsetHeight'), 30);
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

import {openTab,wait} from './tab.mjs';
import {world} from './world.mjs';
import assert from 'node:assert/strict';
const tab=await openTab({env:{WORLD:world}});
const {read,keep,send,until}=tab;
const click=op=>read('document.querySelector("#planner [data-do='+op+']").click()');
const key=async code=>{for(const type of ['keyDown','keyUp'])await send('Input.dispatchKeyEvent',{type,code,key:code.slice(-1).toLowerCase()})};
const pin=async(x,y,expected)=>{
 const rect=await read('document.querySelector("canvas").getBoundingClientRect().toJSON()');
 for(const type of ['mousePressed','mouseReleased'])await send('Input.dispatchMouseEvent',{type,x:rect.width*x,y:rect.height*y,button:'left',clickCount:1});
 await until('document.querySelector(".sites span").textContent.includes('+JSON.stringify(expected)+')','pin '+expected,10000);
};
try{
 await until('document.querySelector("#joining")?.offsetWidth===innerWidth && document.querySelector("#joining").offsetHeight===innerHeight','full-screen loading');
 await keep('city-loading');
 console.log('ready',await tab.firstFrame());
 assert(await read('document.querySelector("#joining").hidden'));
 await click('select');
 await click('remove');
 await until('document.querySelectorAll(".roster .idle").length===2','available');
 await key('KeyQ');
 await pin(.71,.57,'1 point selected');
 await click('clear');
 await key('KeyM');
 await pin(.35,.54,'1/2');
 await pin(.71,.54,'2 points');
 await keep('city-points');
 await read('document.querySelector("#planner input").value="bench and tree";document.querySelector("#planner form").requestSubmit()');
 await until('document.querySelector(".sites").hidden&&document.querySelectorAll(".roster .building").length===2','two jobs');
 assert(await read('document.querySelector(".sites").offsetHeight===0'));
 assert(await read('!performance.getEntriesByType("resource").some(r=>r.name.endsWith("/opening"))'));
 await click('all');
 await until('document.querySelector(".count").textContent.includes("paused")','pause');
 await click('toggle');
 await wait(500);
 await keep('city-blueprints');
 assert.deepEqual(tab.complaints,[]);
 console.log('PASS loading, Q, clear, M, 2 pins, batch assignment, blueprints');
}finally{
 console.log(await read('document.querySelector(".sites")?.innerText+" "+document.querySelector("#planner output")?.innerText'),tab.complaints.slice(-3));
 await tab.close();
}

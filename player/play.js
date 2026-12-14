// `query` is the page's query without `user`, the Roblox name or id of who plays, and `place`, the id of the place
// to pull from Roblox; `gpu` in it runs the first test this page had.
export async function play(worker, result, report, query, user, place) {
 const started=performance.now(),test=query.includes('gpu');
 const canvas=document.querySelector('canvas'), diagnostics=[];
 // Whether the game has drawn its first frame and takes input.
 let ready=false;
 const record=e=>{if(diagnostics.length<6)diagnostics.push(String(e))};
 const fail=e=>{document.querySelector('#joining').hidden=true;hint.textContent='World could not start';return report({failure:String(e),stack:e.stack,diagnostics})};
 if(test){
 const error=console.error;console.error=(...a)=>{record(a.join(' '));error(...a)};
 const request=GPUAdapter.prototype.requestDevice;
 GPUAdapter.prototype.requestDevice=async function(...a){
 const device=await request.apply(this,a);device.addEventListener('uncapturederror',e=>record(e.error.message));return device};
 }
 window.addEventListener('error',e=>record(e.message));
 window.addEventListener('unhandledrejection',e=>record(e.reason));
 // To play, the canvas fills the window and follows its size; a test keeps 960 by 540 unless the query says `fill`.
 // The game lays its GUI out in the canvas's pixels, so a canvas pixel is a CSS pixel: a sharper picture on a
 // dense display (`sharp` in the query) also makes the GUI smaller.
 const fill=!test&&(!query.includes('paced')||query.includes('fill'));
 // Sample thin geometry above CSS resolution, bounded on large displays.
 const scale=()=>query.includes('native')?1:Math.max(1,Math.min(2,
  Math.max(devicePixelRatio,1.5),Math.sqrt(4200000/Math.max(1,canvas.clientWidth*canvas.clientHeight))));
 const fit=()=>{const dense=scale();canvas.width=Math.max(1,Math.round(canvas.clientWidth*dense));canvas.height=Math.max(1,Math.round(canvas.clientHeight*dense))};
 if(fill){document.documentElement.classList.add('fill');fit()}
 // An opaque loader needs no extra 49 MB scene. Keep the snapshot for explicit opening benchmarks.
 const showBoot=!user&&!place&&!test&&!query.includes('bake')&&query.includes('opening');
 const snapshot=showBoot?fetch('opening').then(r=>r.status===200?r.arrayBuffer():null).catch(()=>null):null;

 const queue=[];
 worker.onmessage=e=>queue.push(e);
 worker.postMessage({query:'?play&'+query.slice(1),user,place,view:[canvas.width,canvas.height]});
 const draw=await import('./draw.js');
 await draw.default();
 let view;
 try{view=await draw.init(canvas)}catch(e){return fail(e)}
 let previewMs;
 if(snapshot)snapshot.then(buffer=>{
  if(!buffer||ready||queue.some(e=>e.data.buffer))return;
  try{
   view.frame(new Uint8Array(buffer),0);
   previewMs=performance.now()-started;

  }catch(e){console.warn('Preview skipped',e)}
 });
 // Where each frame's time goes (perf.js): shown with `perf` in the query or F2, and told to the server.
 const {watch}=await import('./perf.js');
 const perf=watch(query,()=>({canvas:[canvas.width,canvas.height],window:[innerWidth,innerHeight],dpr:devicePixelRatio,scene:(view.stats().match(/parts \d+ meshes \d+ lights \d+/)||[''])[0]}));
 // When the page last asked the worker to advance, and by how many steps.
 let asked=0,advanced=0;
 // The last step at which the game still asked for a file: the place had loaded by then.
 let loadedAt=0;
 if(fill)new ResizeObserver(()=>{
 const before=[canvas.width,canvas.height];fit();
 if(canvas.width===before[0]&&canvas.height===before[1])return;
 view.resize(canvas.width,canvas.height);if(ready)worker.postMessage({view:[canvas.width,canvas.height]})}).observe(canvas);
 // Sound: the worker mixes what the player hears, a worklet plays it (sound.js). A browser lets a page be heard
 // only after a key or a press, so the first one starts it; what was mixed before that is not played.
 let audio,speaker;const heard={frames:0,sent:0,peak:0};
 try{
 audio=new AudioContext({sampleRate:48000,latencyHint:'interactive'});
 await audio.audioWorklet.addModule('sound.js');
 speaker=new AudioWorkletNode(audio,'game-sound',{numberOfInputs:0,outputChannelCount:[2]});
 speaker.connect(audio.destination);
 }catch(e){record('no sound: '+e)}
 // A falling voiced "oo" and a short filtered breath for the final "f".
 let oof;
 function playOof(){
  if(!audio||audio.state!=='running')return;
  if(!oof){
   const rate=audio.sampleRate;
   oof=audio.createBuffer(1,Math.round(rate*0.34),rate);
   const samples=oof.getChannelData(0);
   let phase=0,low=0;
   for(let i=0;i<samples.length;i++){
    const t=i/rate;
    phase+=2*Math.PI*(95+115*Math.exp(-11*t))/rate;
    const env=Math.min(1,t/0.012)*Math.max(0,1-(t/0.245)**2);
    const voice=Math.sin(phase)+0.64*Math.sin(2*phase)+0.22*Math.sin(3*phase)+0.12*Math.sin(6*phase);
    const noise=Math.random()*2-1;
    low+=0.35*(noise-low);
    samples[i]=0.24*env*voice+0.105*(noise-low)*Math.exp(-(((t-0.219)/0.042)**2));
   }
  }
  const source=audio.createBufferSource();
  source.buffer=oof;source.connect(audio.destination);source.start();
 }
 const wake=()=>{if(audio&&audio.state==='suspended')audio.resume().catch(record)};
 // The worklet's own count of what it played, for a paced test's report.
 const played=()=>speaker?new Promise(done=>{speaker.port.onmessage=({data})=>done({...data,state:audio.state});speaker.port.postMessage('report');setTimeout(()=>done({state:audio.state,silent:true}),500)}):Promise.resolve({state:'none'});
 // Every key goes to the game by its code; the host knows which ones Roblox names.
 const modelReport=(await import('./models.js')).models(worker,()=>ready);
 const inventory=(await import('./items.js')).cityItems(worker,wake);
 let plannerReport;
 try{
  const ui=await import('./planner.js');
  plannerReport=ui.planner(worker,()=>ready);
 }catch(e){console.warn('Planner unavailable',e)}
 const held=new Set();
 // The mouse, in canvas pixels: where it is, or how far it moved while the game holds it. The game holds it to
 // turn the camera; the page then asks the browser to hold it too (pointer lock), which hides it and lets it
 // move without end. A browser may refuse, so the moves are sent the same way with or without its hold.
 // Moves wait for the next frame or the next key, button or wheel, so a fast mouse sends one message a frame
 // and the game still hears everything in the order it happened.
 let at=null,moved=[0,0],wanted=false;
 const flush=()=>{
 if(moved[0]||moved[1]){worker.postMessage({motion:moved});moved=[0,0]}
 if(at){worker.postMessage({mouse:at});at=null}};
 const point=e=>{const b=canvas.getBoundingClientRect();return [(e.clientX-b.left)*canvas.width/b.width,(e.clientY-b.top)*canvas.height/b.height]};
 const holding=()=>document.pointerLockElement===canvas;
 canvas.onpointermove=e=>{
 if(!ready)return;
 if(holding()||wanted){const b=canvas.getBoundingClientRect();moved[0]+=e.movementX*canvas.width/b.width;moved[1]+=e.movementY*canvas.height/b.height}
 else at=point(e)};
 // Roblox counts the buttons left, right, middle; the browser left, middle, right.
 const button=(e,down)=>{
 if(!ready||e.button>2)return;
 if(down){canvas.setPointerCapture(e.pointerId);denied=false;wake()}
 if(!holding())at=point(e);
 flush();worker.postMessage({button:[1,3,2][e.button],down})};
 canvas.onpointerdown=e=>button(e,true);
 canvas.onpointerup=e=>button(e,false);
 canvas.oncontextmenu=e=>e.preventDefault();
 // One notch of a wheel is 100 pixels here; forward is negative.
 canvas.addEventListener('wheel',e=>{e.preventDefault();if(ready){flush();worker.postMessage({wheel:-e.deltaY/100})}},{passive:false});
 // Hold and show the mouse as the game asks, each frame: the camera turning with the right button holds it
 // where it is. The browser only grants a hold after a press, and the player's Escape ends it: asked again at the next press.
 const cursors=['none','default','pointer','text','grab','grabbing'];
 let asking=false,denied=false,refused;
 document.addEventListener('pointerlockchange',()=>{asking=false;if(!holding())denied=true});
 document.addEventListener('pointerlockerror',()=>{asking=false;denied=true});
 function hold(pointer){
 canvas.style.cursor=cursors[pointer>>8]||'default';
 const lock=pointer&255;wanted=lock>0;
 if(lock&&!holding()&&!asking&&!denied&&document.hasFocus()){asking=true;Promise.resolve(canvas.requestPointerLock()).catch(e=>{refused=String(e)})}
 else if(!lock&&holding())document.exitPointerLock()}
 function key(code,down){
 if(!ready)return;
 if(down)held.add(code);else if(!held.delete(code))return;
 flush();worker.postMessage({key:code,down})}
 onkeydown=e=>{
 // A key pressed on one of the page's own buttons is the button's.
 if(e.target instanceof HTMLButtonElement||e.target?.closest?.("#models,#planner,input,textarea,select,[contenteditable]"))return;
 if(ready)inventory.key(e);
 // Shortcuts stay the browser's. macOS sends no keyup for a key pressed with Command, so it would stick.
 const shortcut=e.metaKey||e.ctrlKey||/^F\d+$/.test(e.code);
 if(!shortcut)e.preventDefault();
 wake();
 if(!e.metaKey||e.code.startsWith('Meta'))key(e.code,true)};
 onkeyup=e=>key(e.code,false);
 let busy=true,prev=0,debt=0,n=0,steps=0;
 const release=()=>{for(const code of held)key(code,false);prev=0;debt=0};
 onblur=()=>{release();if(ready)worker.postMessage({focus:false})};
 onfocus=()=>{if(ready)worker.postMessage({focus:true})};
 // The place's sync with Roblox, when the server has a key and names a place to save to (sync.mjs): a button
 // that sends the place file this tab loaded back to Roblox as a new version. A save changes the place on
 // Roblox, so the button asks first and says which place; publishing, which players get, is a choice of its own.
 const bar=document.getElementById('sync');let target;
 const choice=(text,act)=>{const b=document.createElement('button');b.textContent=text;b.onclick=()=>{b.blur();act()};return b};
 // What would be sent: the file this tab loaded, from the place the page's address named or from the server's own.
 const loaded=()=>!place?'the place file this server loaded to':place===target?`the file this tab loaded from place ${place} back to`:`the file this tab loaded from place ${place} to another place,`;
 const offer=()=>bar.replaceChildren(choice('Save to Roblox',()=>bar.replaceChildren(
 `Send ${loaded()} Roblox place ${target} as a new version?`,
 choice('Save',()=>upload(false)),choice('Save and publish',()=>upload(true)),choice('Cancel',offer))));
 const upload=publish=>{bar.replaceChildren(publish?'Publishing to Roblox...':'Saving to Roblox...');worker.postMessage({save:{publish}})};
 // A save Roblox refused, and one whose answer never came (it may have been made), are told apart.
 const saved=told=>bar.replaceChildren(told.unknown?'The save is in doubt: '+told.error:told.error?'Roblox did not take the place: '+told.error
 :`Place ${told.placeId} is at version ${told.version} on Roblox, ${told.published?'published':'saved and not published'}.`,choice('OK',offer));
 const sync=()=>fetch('sync').then(answer=>answer.json()).then(can=>{if(can.save){target=can.placeId;offer();bar.hidden=false}}).catch(record);
 let raf=0,firstTick=0;
 // A paced test runs at the display's rate. It may start a script in the game after a second (or `at` steps), presses keys
 // once this many steps have run, reports at `end`, and fails unless the script's lines say what it `needs`.
 const tests={
 walk:{keys:[[0,'KeyW',true],[120,'KeyW',false]],end:120},
 // Nobody touches anything for ten seconds: what the place costs by itself, for the meter and the profiler.
 idle:{keys:[],end:600},
 // Stand still while content arrives; `steps=` in the query says for how long.
 look:{says:'BARE',keys:[],end:+(query.match(/steps=(\d+)/)||[0,600])[1]},
 prompt:{script:'prompt.luau',says:'PROMPT',keys:[[120,'KeyE',true],[135,'KeyE',false]],end:210,needs:'PROMPT triggered'},
 fall:{script:'fall.luau',says:'FALL',keys:[[480,'KeyW',true],[540,'KeyW',false]],end:570,needs:'FALL walked'},
 // A car's seat takes the player who lands on it, W drives the car away, and a jump lets go (the place must have a car).
 pose:{script:'pose.luau',at:120,says:'POSE',keys:[],end:900,needs:'POSE client ok'},
 drive:{script:'drive.luau',at:300,says:'DRIVE',keys:[[420,'KeyW',true],[500,'KeyW',false],[560,'Space',true],[570,'Space',false]],end:700,needs:'DRIVE left'},
 // Turn the camera with the right button held, then zoom out with the wheel: what the page's listeners send.
 // Play one of Roblox's own sounds in the game; the worklet must have played it.
 // It starts once the place's content has arrived, when the game keeps to the clock: the sound is mixed
 // a game step at a time, so a game that runs late leaves the device waiting.
 // A browser lets a page be heard only after a key or a press of the player's own, so the browser delivers one first.
 sound:{script:'sound.luau',at:360,says:'SOUND',keys:[],real:[[300,'keyDown',{code:'KeyC',key:'c',windowsVirtualKeyCode:67}],[306,'keyUp',{code:'KeyC',key:'c',windowsVirtualKeyCode:67}]],end:560,needs:'SOUND ended',hears:true},
 // The same through the browser's own input: a press of the
 // right button, the mouse dragged while the browser holds it for the game, a release, then the wheel.
 // The camera must have turned and backed away. Whether the browser held the mouse is reported (`holds`,
 // `refused`): one without a window refuses.
 pointer:{keys:[],real:[
 [120,'mouseMoved',{}],[125,'mousePressed',{button:'right',buttons:2,clickCount:1}],
 ...Array.from({length:24},(_,i)=>[135+i,'mouseMoved',{dx:10*(i+1),button:'right',buttons:2}]),
 [180,'mouseReleased',{button:'right',clickCount:1}],[210,'mouseWheel',{deltaX:0,deltaY:400}]],end:300,turns:true},
 // The window changes size while the game runs (run it with `fill`): the canvas and the game's viewport follow.
 resize:{script:'view.luau',says:'VIEW',keys:[],real:[[120,'Emulation.setDeviceMetricsOverride',{width:1000,height:600,deviceScaleFactor:1,mobile:false}]],end:240,needs:'VIEW 1000, 600'},
 // The character wears its player's Roblox avatar: the game says what it has on, seen from the front.
 skin:{script:'skin.luau',both:true,at:240,says:'SKIN',keys:[],end:300,needs:'SKIN client loaded true'},
 // Runs probe.luau, a script written for the occasion, in the game and reports its lines that say PROBE.
 // `both` in the query runs it on the server as well, and `end=<n>` lets it run to step n.
 probe:{script:'probe.luau',both:query.includes('both'),at:240,says:'PROBE',keys:[],end:+(query.match(/end=(\d+)/)||[])[1]||300},
 mouse:{keys:[],acts:[[120,{mouse:[480,270]}],[121,{button:2,down:true}],[150,{motion:[240,0]}],[180,{button:2,down:false}],[210,{wheel:-4}]],end:300},
 };
 const paced=query.includes('paced')&&tests[Object.keys(tests).find(name=>query.includes(name))||'walk'];
 const source=paced.script&&await (await fetch(paced.script)).text(),said=[];
 const press=(code,down)=>dispatchEvent(new KeyboardEvent(down?'keydown':'keyup',{code}));
 // An input event for the browser to deliver: a key, or the mouse at the canvas's center (plus `dx` pixels across).
 // A name with a dot is another of its debugging methods, sent as it is (a new window size).
 const deliver=(type,{dx=0,...params})=>{
 const b=canvas.getBoundingClientRect();
 const event=type.includes('.')?{method:type,params}:type.startsWith('key')?{method:'Input.dispatchKeyEvent',params:{type,...params}}:{method:'Input.dispatchMouseEvent',params:{type,x:b.left+b.width/2+dx,y:b.top+b.height/2,...params}};
 return fetch('/input',{method:'POST',body:JSON.stringify(event)}).then(answer=>{if(!answer.ok)answer.text().then(record)})};
 const plan=paced?[...(paced.real||[]).map(([at,type,params])=>[at,()=>deliver(type,params)]),...paced.keys.map(([at,code,down])=>[at,()=>press(code,down)]),...(paced.acts||[]).map(([at,message])=>[at,()=>worker.postMessage(message)])].sort((a,b)=>a[0]-b[0]):[];
 // A test's script runs as a LocalScript does, and for a test that says `both` on the server as well.
 if(source)plan.unshift([paced.at||60,()=>{if(paced.both)worker.postMessage({script:source,server:true});worker.postMessage({script:source,server:false})}]);
 // `profile` in the query times the game's steps scope by scope from the first one, or from the step `profile=<n>` names,
 // to the test's last; the outcome carries the times.
 if(paced&&query.includes('profile')){plan.push([+(query.match(/profile=(\d+)/)||[])[1]||0,()=>worker.postMessage({profile:true})]);plan.sort((a,b)=>a[0]-b[0])}
 const schedule=()=>{cancelAnimationFrame(raf);raf=requestAnimationFrame(tick)};
 const tick=t=>{
 if(document.hidden)return;
 perf.tick(t);
 if(prev)debt=Math.min(4,debt+(t-prev)*.06);
 prev=t;
 if(!busy&&debt>=1){const advance=Math.floor(debt);debt-=advance;busy=true;steps+=advance;flush();asked=performance.now();advanced=advance;worker.postMessage({advance,check:paced&&steps>=paced.end})}
 schedule()
 };
 document.onvisibilitychange=()=>{release();perf.pause();if(!document.hidden&&!test)schedule()};
 function pixels(){
 const c=document.createElement('canvas');c.width=96;c.height=54;
 const g=c.getContext('2d');g.drawImage(canvas,0,0,96,54);
 const data=g.getImageData(0,0,96,54).data,rgba=new Uint32Array(data.buffer);
 // The mean color of a strip left of the middle and just below it: the ground, in a flat place seen from behind the player.
 const strip=[0,0,0];let count=0;
 for(let y=27;y<32;y++)for(let x=5;x<33;x++){count++;for(let c=0;c<3;c++)strip[c]+=data[(y*96+x)*4+c]}
 return {colors:new Set(rgba).size,hash:rgba.reduce((h,v)=>Math.imul(h^v,16777619),2166136261)>>>0,strip:strip.map(v=>Math.round(v/count))}
 }
 // The canvas as it is now, kept by the server. Taken in the frame's own task: the browser clears a presented WebGPU canvas after.
 const shot=()=>query.includes('shot')?new Promise(done=>canvas.toBlob(done,'image/png')).then(body=>fetch('/shot',{method:'POST',body})):Promise.resolve();
 const track={next:0,cams:[],pointers:[],holds:[]};
 const timing={sum:[0,0,0,0],max:[0,0,0,0],n:0,slow:[],series:[]},host=[];
 let send=performance.now();
 worker.onmessage=({data})=>{
 try{
 if(data.failure)return fail(data.failure);
 if(data.saved)return saved(data.saved);
 inventory.read(data.logs||[]);
 if(plannerReport){
  try{plannerReport(data.logs||[])}
  catch(error){console.warn('Planner stopped',error);plannerReport=null}
 }
 modelReport(data.logs||[],data.host||[]);
 if(data.logs?.some(line=>line.endsWith("BARE CITY_DIED")))playOof();
 const f=new Uint8Array(data.buffer);
 if(n===0&&query.includes('bake')&&!place&&!user)fetch('opening',{method:'POST',body:f});
 const t=performance.now();const changed=view.frame(f,steps/60);n++;const cam=[...view.camera()];
 // Where a frame's time went: the worker's steps, its packet, and the page's draw; the slowest of each, and the bytes.
 const cost=[...(data.ms||[0,0]),performance.now()-t,f.byteLength];
 if(data.files)loadedAt=steps;
 if(asked)perf.sample({at:performance.now(),trip:t-asked,step:cost[0],packet:cost[1],draw:cost[2],steps:advanced,bytes:cost[3],files:data.files||0});
 timing.sum=timing.sum.map((v,i)=>v+cost[i]);timing.max=timing.max.map((v,i)=>Math.max(v,cost[i]));timing.n++;
 // Each frame's step count and costs, for a report of when the time went (`series` in the query).
 if(query.includes('series')&&timing.series.length<4000)timing.series.push([steps,+cost[0].toFixed(1),+cost[1].toFixed(1)]);
 // The slowest packets and what each carried.
 timing.slow.push({ms:cost[1],bytes:cost[3],n,carried:data.carried});timing.slow.sort((a,b)=>b.ms-a.ms);timing.slow.length=Math.min(timing.slow.length,6);
 if(data.sound){
 if(query.includes('series')){heard.at??=[];if(heard.at.length<60)heard.at.push(+performance.now().toFixed(1))}
 heard.frames+=data.sound.length/2;for(const sample of data.sound)heard.peak=Math.max(heard.peak,Math.abs(sample));
 if(speaker&&audio.state==='running'){heard.sent+=data.sound.length/2;speaker.port.postMessage(data.sound,[data.sound.buffer])}}
 for(const line of data.host||[])if(!line.startsWith('[host] request')||query.includes('requests'))if(host.length<400)host.push(line);
 if(n===1){ready=true;document.querySelector('#joining').hidden=true;result.initial={startupToSubmitMs:performance.now()-started,changed,cam,previewMs,submitMs:performance.now()-t,bytes:f.byteLength,loadMs:data.load};hint.textContent='WASD move   Space jump   E pick up beacon   1–9 equip';setTimeout(()=>hint.classList.add('gone'),10000);if(!test)sync()}
 if(!test){hold(data.pointer);
 // For a paced test's report: the camera twice a second, and each change in how the game holds and shows the mouse.
 if(paced&&steps>=track.next){track.next+=30;track.cams.push([steps,...cam.slice(0,3).map(v=>+v.toFixed(2))])}
 if(paced&&data.pointer!==track.pointers.at(-1)?.[1])track.pointers.push([steps,data.pointer]);
 if(paced&&holding()!==Boolean(track.holds.at(-1)?.[1]))track.holds.push([steps,holding()])}
 if(test){
 if(n===1){result.initial.pixels=pixels();key('KeyW',true);result.trips=[]}
 else result.trips.push([t-send,changed,f.byteLength]);
 if(n===31){key('KeyW',false);result.final={cam,pixels:pixels(),n,steps,logs:data.logs,scene:view.stats()};const kept=shot();setTimeout(()=>kept.then(()=>report({diagnostics})),400);return}
 requestAnimationFrame(()=>{steps+=4;send=performance.now();worker.postMessage({advance:4,check:n===30})});
 }else{
 busy=false;
 if(n===1){firstTick=performance.now();schedule();if(paced)result.initial.pixels=pixels()}
 while(plan.length&&steps>=plan[0][0])plan.shift()[1]();
 if(paced.says)said.push(...data.logs.filter(line=>line.includes(paced.says)||line.includes('Error')||line.includes('CITY_ITEM ')));
 if(paced&&steps>=paced.end){
 cancelAnimationFrame(raf);
 const outcome={elapsed:performance.now()-firstTick,steps,n,cam,canvas:[canvas.width,canvas.height,innerWidth,innerHeight],pixels:pixels(),logs:data.logs,scene:view.stats(),timing:{mean:timing.sum.map(v=>v/timing.n),max:timing.max,slow:timing.slow,series:timing.series},perf:perf.summary(),loadedAt,host,...track};
 if(paced.says)outcome.said=said;
 if(data.profile)outcome.profile=data.profile;
 if(paced.needs&&!said.some(line=>line.includes(paced.needs)))outcome.failure='the game never said: '+paced.needs;
 if(paced.turns){
 outcome.refused=refused;const [first,last]=[track.cams[0],track.cams.at(-1)];
 if(Math.abs(last[1]-first[1])<1)outcome.failure='the camera never turned';
 else if(Math.hypot(last[1]-first[1],last[3]-first[3])<15)outcome.failure='the camera never backed away'}
 played().then(told=>{
 outcome.sound={mixed:heard,played:told};
 // At least two seconds of it, and every frame the speaker was handed.
 if(paced.hears&&!(told.peak>0.01&&heard.sent>=96000&&told.played===heard.sent))outcome.failure='the page played no sound, or not all of it';
 return shot()}).then(()=>report(outcome));return
 }
 }
 }catch(e){fail(e)}
 };

 for(const event of queue)worker.onmessage(event);
}

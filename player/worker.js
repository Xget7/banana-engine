const now=()=>performance.now();
// The first message starts the run: the page's query string and, to play, the canvas's size.
onmessage=async({data:{query,user,place,view}})=>{
const r={};
try{
 const start=now();
 if(place&&!/^\d+$/.test(place))throw Error('Invalid place ID');
 const moduleReady=WebAssembly.compileStreaming(fetch('browser.wasm'));
 const packageReady=fetch('packages/boot').then(async answer=>{
  if(!answer.ok)return {files:await (await fetch('packages/index')).json(),hot:new Map()};
  const buffer=await answer.arrayBuffer();
  const n=new DataView(buffer).getUint32(0,true),base=n+4;
  const index=JSON.parse(new TextDecoder().decode(new Uint8Array(buffer,4,n)));
  return {files:index.files,hot:new Map(index.hot.map(([path,off,size])=>[path,new Uint8Array(buffer,base+off,size)]))};
 });
 const worldReady=fetch(place?'sync/place?id='+place:'world').then(async got=>{
  if(!got.ok)throw Error('Could not load place (HTTP '+got.status+')');
  return new Uint8Array(await got.arrayBuffer());
 });
 const scriptsReady=Promise.all(['items','models','planner','bare','crew-motion'].map(async name=>{
  const response=await fetch(name+'.luau');
  if(!response.ok&&name!=='planner')throw Error('Missing '+name+'.luau');
  return response.ok?response.text():'';
 }));
 importScripts('browser.js');
 const t=now();
 const mod=await moduleReady;
 const t2=now();
 // What the host prints (each web request it makes, each thread it's refused), for the page's report.
 const said=[];
 // Files read from the server since the last packet: Roblox's packages here, and each request the host makes.
 let fetched=0;
 const M=await Rook({print:line=>said.push(line),printErr:line=>said.push(line),instantiateWasm(imports,done){const inst=new WebAssembly.Instance(mod,imports);done(inst,mod);return inst.exports}});
 // `trace=4` in the query shows Rook's messages down to debug (why a file didn't load); warnings and up without it.
 const level=(query.match(/trace=(\d)/)||[])[1];if(level)M._trace(+level);
 r.start={jsAndFetch:t-start,compile:t2-t,instantiateAndMain:now()-t2,total:now()-start};
 r.transfer=performance.getEntriesByType('resource').map(e=>[e.name.split('/').pop(),e.encodedBodySize,e.decodedBodySize]);
 // Roblox's client packages as the server lists them, where the host looks for them.
 // Each is a file whose bytes are fetched the first time something reads it.
 const root=M.UTF8ToString(M._packages()>>>0),dirs=new Set();
 const {files,hot}=await packageReady;
 for(const [path,size] of files){
 const at=root+'/'+path,cut=at.lastIndexOf('/'),dir=at.slice(0,cut);
 if(!dirs.has(dir)){dirs.add(dir);M.FS.mkdirTree(dir)}
 const node=M.FS.createFile(dir,at.slice(cut+1),{},true,false);
 let bytes=hot.get(path);
 Object.defineProperty(node,'contents',{get(){
 if(!bytes){
 const xhr=new XMLHttpRequest();xhr.open('GET','packages/'+path.split('/').map(encodeURIComponent).join('/'),false);
 xhr.responseType='arraybuffer';xhr.send();
 if(xhr.status!==200)throw new M.FS.ErrnoError(29);
 bytes=new Uint8Array(xhr.response);fetched++;r.packageReads=(r.packageReads||0)+1;r.packageBytes=(r.packageBytes||0)+bytes.length}
 return bytes},set(value){bytes=value}});
 node.usedBytes=size;
 }
 r.packageFiles=dirs.size&&M.FS.readdir(root).length-2;
 // The place: the server's own file, or the one Roblox has under the id the page named, which the server
 // pulls with its key (sync.mjs).
 const world=await worldReady;
 const [items,models,planner,bare,motion]=await scriptsReady;
 // Roblox's own camera, controls and GUI scripts, unless the query says `nocore`.
 const core=query.includes('play')&&!query.includes('nocore');M._core_scripts(+core);
 // Bytes for the next call go in the room the host reserves for them.
 // Raw Wasm i32 pointers above 2 GiB need unsigned offsets in JS.
 // Reserve first: it can grow the memory, which replaces HEAPU8.
 const give=text=>{const bytes=new TextEncoder().encode(text),at=M._reserve(bytes.length)>>>0;M.HEAPU8.set(bytes,at)};
 // `oracle`: the place stands still, as it does on Roblox when a Luau task's script runs in it, and the probe the
 // server names is run there (oracle.mjs). A probe is a chunk that returns a list of strings without waiting.
 // Here each is printed, one print a line: what was printed is the report.
 if(query.includes('oracle')){
 const probe=await fetch('probe');
 if(!probe.ok)throw Error('the server names no probe: it is started with PROBE set to a Luau file');
 const at=M._reserve(world.length)>>>0;M.HEAPU8.set(world,at);
 if(!M._still())throw Error('the place did not load');
 give('local lines = (function()\n'+await probe.text()+'\nend)()\nfor _, line in lines do print(line) end');
 const began=now(),entries=M.UTF8ToString(M._ask()>>>0).split('\x1e').filter(Boolean);
 const of=kind=>entries.filter(entry=>entry[0]===kind).map(entry=>entry.slice(1));
 postMessage({...r,oracle:{ms:now()-began,lines:of('0'),warnings:of('2'),errors:of('3')}});return}
 // Who plays: the Roblox user the page named, by name or by id, whose avatar the character wears.
 // Roblox says who that is, through the page's server as every request goes. Without one it's Roblox's own account, user 1.
 if(user){
 if(!/^\w{3,20}$|^\d+$/.test(user))throw Error('not a Roblox user name or id: '+user);
 const ask=async(method,url,body)=>{
 const answer=await fetch('relay',{method:'POST',headers:{'x-relay-method':method,'x-relay-url':url,...(body&&{'x-relay-h-content-type':'application/json'})},body});
 if(!answer.headers.get('x-relay'))throw Error('Roblox could not be asked who '+user+' is: '+(answer.headers.get('x-relay-error')||'the relay answered '+answer.status));
 return answer.ok?answer.json():null};
 const found=/^\d+$/.test(user)?await ask('GET','https://users.roblox.com/v1/users/'+user)
 :(await ask('POST','https://users.roblox.com/v1/usernames/users',JSON.stringify({usernames:[user],excludeBannedUsers:false})))?.data?.[0];
 if(!found?.id)throw Error('Roblox knows no user '+user);
 give(found.name);M._player(found.id);r.player=[found.name,found.id];
 }
 const ptr=M._reserve(world.length)>>>0;M.HEAPU8.set(world,ptr);
 const t3=now();r.scripts=M._load();r.loadJoin=now()-t3;
 const logs=()=>M.UTF8ToString(M._logs()>>>0).trim().split('\n').filter(Boolean);
 const pos=()=>{M._position();return logs()};
 const run=n=>{for(let i=0;i<n;i++)M._step()};
 const key=(code,down)=>{give(code);M._key(+down)};
 const script=(source,server)=>{give(source);const failure=M.UTF8ToString(M._script(+server)>>>0);if(failure)throw Error(failure)};
 // The first packet is the whole scene; each one after is what changed since.
 const packet=()=>{const len=M._snapshot(), p=M._ptr()>>>0;return M.HEAPU8.slice(p,p+len).buffer};
 if(query.includes('play')){
 script(`
local players = game:GetService("Players")
-- Clearview has no spawn. Keep any authored spawns and their rules.
if not workspace:FindFirstChildWhichIsA("SpawnLocation",true) then
 local hit = workspace:Raycast(Vector3.new(320,900,2500),Vector3.new(0,-830,0))
 local center = Vector3.new(320, hit and hit.Position.Y or 421.83, 2500)
 local gold = Color3.fromRGB(255,221,25)
 local slate = Color3.fromRGB(31,37,50)
 local function block(class,name,size,offset,color,angle)
  local b = Instance.new(class)
  b.Name = name
  b.Anchored = true
  b.Size = size
  b.Color = color
  b.Material = Enum.Material.SmoothPlastic
  b.CFrame = CFrame.new(center + offset) * CFrame.Angles(0,angle or 0,0)
  b.CanCollide = class == "SpawnLocation"
  if b.CanCollide then
   b.Neutral = true
   b.Enabled = true
   b.Duration = 0
  end
  b.Parent = workspace
  return b
 end
 block("SpawnLocation","ClearviewSpawn",Vector3.new(10,0.24,10),Vector3.new(0,0.1,0),gold)
 block("Part","SpawnInset",Vector3.new(9.45,0.04,9.45),Vector3.new(0,0.235,0),slate)
 for i=0,3 do
  local a = math.pi*i/2
  local x,z = math.sin(a),math.cos(a)
  block("Part","SpawnMark",Vector3.new(2.4,0.04,0.6),Vector3.new(x*2.45,0.27,z*2.45),gold,a)
 end
 players.CharacterAutoLoads = true
end
players.RespawnTime = 3
local function watch(character)
 local humanoid = character:WaitForChild("Humanoid")
 humanoid.Died:Once(function()
  print("BARE CITY_DIED")
 end)
end
local p = players:GetPlayers()[1]
p.CharacterAdded:Connect(watch)
if p.Character then task.spawn(watch, p.Character) end
`,true);
 script(items,true);
 script(models,true);
 if(planner){script(planner,true);script(motion,true);script(motion,false)}
 if(view)M._viewport(...view);
 // Without Roblox's scripts, the lab's own: WASD and a camera that follows from behind.
 if(!core)M._controls();
 // With them, Roblox's own interface is hidden unless the query says `chrome`.
 else if(!query.includes('chrome'))script(bare,false);
 // What the game said while it started goes with the first frame.
 run(3);const early=logs();
 // What the player hears over the steps just run: 800 frames a step at 48 kHz, left and right interleaved.
 // Nothing is sent for silence.
 const hear=steps=>{const n=steps*800;if(!M._hear(48000,n))return;return new Float32Array(M.HEAPU8.buffer,M._heard()>>>0,n*2).slice()};
 // Where the steps' time went, scope by scope, since the page asked for it (`profile` in its query): a build without
 // the recorder has nothing to say. Lines of depth, calls, microseconds and name, a parent before its callees.
 let profiling=false;const profile=()=>{profiling=false;M._profile(0);return M.UTF8ToString(M._profile_text()>>>0)};
 const send=(check,stepMs=0,sound,before=[])=>{const a=now();const buffer=packet();const files=fetched+said.filter(line=>line.startsWith('[host] request')).length;fetched=0;postMessage({buffer,sound,files,logs:[...before,...(check?pos():logs())],host:said.splice(0),ms:[stepMs,now()-a],carried:M.UTF8ToString(M._carried_text()>>>0),pointer:M._pointer(),load:r.loadJoin,profile:check&&profiling?profile():undefined},sound?[buffer,sound.buffer]:[buffer])};
 // A key that goes down and comes up between two steps stays down through the next one. Roblox's control scripts read
 // the keys once a frame, so a tap shorter than a frame (a long one, while the game runs late) would never be seen: a
 // jump lost. `fresh` holds the keys pressed since the last step and `late` the releases kept back for them.
 const fresh=new Set,late=new Set;
 const press=(code,down)=>{
 if(!down){if(fresh.has(code))late.add(code);else key(code,0);return}
 // Pressed again before the step: the release kept back never happened.
 if(!late.delete(code)){fresh.add(code);key(code,1)}};
 const stepped=()=>{fresh.clear();for(const code of late)key(code,0);late.clear()};
 onmessage=({data:d})=>{try{
 if('key' in d)press(d.key,d.down);
 else if('mouse' in d)M._mouse_move(...d.mouse);
 else if('motion' in d)M._mouse_motion(...d.motion);
 else if('button' in d)M._mouse_button(d.button,+d.down);
 else if('wheel' in d)M._wheel(d.wheel);
 else if('focus' in d)M._focus(+d.focus);
 else if('view' in d)M._viewport(...d.view);
 else if('profile' in d){if(M._profile){M._profile(1);profiling=true}}
 else if('planner' in d){
 const {op,value}=d.planner;
 if(typeof op==='string'&&/^[a-z0-9_]{1,40}$/i.test(op)&&typeof value==='string'&&value.length<=1000){
  // Decimal byte escapes make arbitrary text data, never a fragment of Luau.
  const text=Array.from(new TextEncoder().encode(value),b=>'\\'+String(b).padStart(3,'0')).join('');
  script(`game:GetService("ServerStorage").CityPlanner:Fire("${op}","${text}")`,true);
 }
 }
 else if('model' in d){
 const {id,op,active,original}=d.model;
 if(['insert','remove'].includes(op)&&Number.isSafeInteger(id)&&id>0)
 script(`game:GetService("ServerStorage").CityModels:Fire("${op}",${id},${active===true},${original===true})`,true);
 }
 else if('item' in d){
 const {op,value}=d.item;
 if(['slot','pickup','load'].includes(op)&&Number.isSafeInteger(value)&&value>0)
 script(`game:GetService("ServerStorage").CityItems:Fire("${op}",${value})`,true);
 }
 else if('script' in d)script(d.script,d.server);
 // The place file this tab loaded goes back to Roblox as a new version, through the server (sync.mjs);
 // the page hears how it went.
 else if('save' in d)fetch('sync/save'+(d.save.publish?'?publish=1':''),{method:'POST',body:world})
 // `unknown`: the save may have been made all the same, as when the server's answer never came.
 .then(async answer=>{const told=await answer.json();return answer.ok?told:{error:told.error||'HTTP '+answer.status,unknown:told.unknown}},
 e=>({error:'This page\'s server did not answer ('+e+'). The place may or may not have its new version: look at its versions on Roblox before saving again.',unknown:true}))
 .then(saved=>postMessage({saved}));
 else{const a=now();run(1);stepped();run(d.advance-1);const sound=hear(d.advance);send(d.check,now()-a,sound)}
 }catch(e){postMessage({failure:String(e)})}};
 send(false,0,undefined,early);return
 }
 let total=0,max=0;
 for(let i=0;i<600;i++){const a=now();M._step();const dt=now()-a;total+=dt;max=Math.max(max,dt)}
 r.frames={n:600,mean:total/600,max,heap:M.HEAPU8.byteLength};
 const log=logs();r.logCount=log.length;r.errors=log.filter(x=>x.includes('Error')).length;
 r.before=pos();key('KeyW',1);run(120);key('KeyW',0);run(30);r.bare=pos();
 if(query.includes('controls')){
 M._controls();key('KeyW',1);run(120);key('KeyW',0);run(30);r.walk=pos();
 key('Space',1);run(12);key('Space',0);r.jump=pos();run(90);r.land=pos();
 }
 if(query.includes('bridge')){
 const n=M._snapshot(),p=M._ptr()>>>0;
 const ack=(msg,xfer=[])=>new Promise(resolve=>{onmessage=({data})=>resolve(data);postMessage(msg,xfer)});
 const shared=new Uint8Array(new SharedArrayBuffer(n));await ack({share:shared.buffer});
 r.bridge=[];
 for(const size of [56,644,n])for(const transfer of [true,false]){
 const src=M.HEAPU8.subarray(p,p+size);
 const start=now();
 for(let i=0;i<300;i++){
 let result;
 if(transfer){const buffer=src.slice().buffer;result=await ack({test:size,buffer},[buffer])}
 else {shared.set(src);result=await ack({test:size})}
 if(result!==src[size-1])throw Error('bridge mismatch');
 }
 r.bridge.push({size,transfer,meanRoundTripMs:(now()-start)/300});
 }
 }
 if(query.includes('scene')){
 const begin=now();const first=packet();r.firstMs=now()-begin;r.bytes=first.byteLength;
 r.stats=M.UTF8ToString(M._stats()>>>0);
 for(const code of ['KeyS','KeyW']){
 let sum=0,worst=0,bytes=0,peak=0;
 key(code,1);
 for(let i=0;i<120;i++){run(1);const a=now();const b=packet();const dt=now()-a;sum+=dt;worst=Math.max(dt,worst);bytes+=b.byteLength;peak=Math.max(peak,b.byteLength)}
 key(code,0);r['walk'+code]={mean:sum/120,worst,avgBytes:bytes/120,peak};
 }
 r.heapScene=M.HEAPU8.byteLength;
 }
 if(query.includes('assets')){
 r.assets=M.UTF8ToString(M._assets()>>>0);
 r.job=[M._job(1)];run(60);r.job.push(M._job(0),M._job(2));logs();
 r.stress=[];for(const op of [0,1,2]){const t=now();M._stress(op);r.stress.push([now()-t,logs().slice(-2)])}
 }
 postMessage(r);
}catch(e){postMessage({...r,failure:String(e),stack:e.stack})}
}

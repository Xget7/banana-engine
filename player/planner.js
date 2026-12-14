function moveComposer(root,onImmersive) {
 const bar=root.querySelector('form'),grip=bar.querySelector('.emblem');
 const restore=document.createElement('button');
 restore.id='return-editor';
 restore.textContent='Show editor / Esc';
 restore.type='button';
 document.body.append(restore);
 const storageKey='waypoint.composer.xy.v1';
 const clamp=(v,lo,hi)=>Math.min(Math.max(lo,v),Math.max(lo,hi));
 let xy,drag;
 function position(x,y){
  const w=bar.offsetWidth,h=bar.offsetHeight;
  if(!w||!h)return;
  const left=clamp(x,22,innerWidth-w-9),top=clamp(y,24,innerHeight-h-12);
  Object.assign(bar.style,{left:left+'px',top:top+'px',right:'auto',bottom:'auto'});
  bar.classList.toggle('below',top<165);
  xy=[left,top];
 }
 function save(){
  try{localStorage.setItem(storageKey,JSON.stringify(xy))}catch{}
 }
 function reset(){
  xy=null;
  for(const key of ['left','top','right','bottom'])bar.style[key]='';
  bar.classList.remove('below');
  save();
 }
 function fit(){if(xy)position(...xy)}
 try{
  const saved=JSON.parse(localStorage.getItem(storageKey));
  if(Array.isArray(saved)&&saved.length===2&&saved.every(Number.isFinite))xy=saved;
 }catch{}
 const observer=new ResizeObserver(fit);
 observer.observe(bar);
 window.addEventListener('resize',fit);
 bar.addEventListener('pointerdown',e=>{
  if(!e.isPrimary||e.button!==0||(!grip.contains(e.target)&&e.target.closest('button,select,input,output,.options')))return;
  const bounds=bar.getBoundingClientRect();
  drag={id:e.pointerId,dx:e.clientX-bounds.left,dy:e.clientY-bounds.top};
  (grip.contains(e.target)?grip:bar).setPointerCapture(e.pointerId);
  bar.classList.add('moving');
  e.preventDefault();
 });
 bar.addEventListener('pointermove',e=>{
  if(e.pointerId===drag?.id)position(e.clientX-drag.dx,e.clientY-drag.dy);
 });
 bar.addEventListener('lostpointercapture',e=>{
  if(e.pointerId!==drag?.id)return;
  drag=null;bar.classList.remove('moving');save();
 });
 grip.ondblclick=reset;
 grip.onkeydown=e=>{
  if(e.key==='Home'){reset();e.preventDefault();return}
  const step={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
  if(!step)return;
  const box=bar.getBoundingClientRect();
  position(box.left+step[0]*12,box.top+step[1]*12);save();e.preventDefault();
 };
 const immersive=()=>document.body.classList.contains('immersive');
 function toggle(on){
  document.activeElement?.blur();
  document.body.classList.toggle('immersive',on);
  onImmersive(on);
  if(!on)fit();
 }
 bar.querySelector('.immerse').onclick=()=>toggle(true);
 restore.onclick=()=>toggle(false);
 window.addEventListener('keydown',e=>{
  if(e.repeat||e.metaKey||e.ctrlKey||e.altKey)return;
  if(e.code==='F8'||(immersive()&&e.key==='Escape')){
   e.preventDefault();e.stopImmediatePropagation();toggle(!immersive());
  }
 },true);
}
// Local scene recipes, in the same order as their server-side construction steps.
const recipes = {
 lights: ['Street lights', 'Set the base', 'Raise the post', 'Fit the crossbar', 'Switch on the lamps'],
 tree: ['Potted tree', 'Place the planter', 'Add the trunk', 'Shape the canopy', 'Fill in the leaves'],
 bench: ['Park bench', 'Set the legs', 'Lay the slats', 'Fit back supports', 'Finish the backrest'],
 path: ['Lighted path', 'Mark the start', 'Lay a second tile', 'Extend the path', 'Finish the light strips']
};
const names = ['', 'Pip', 'Reef'];
const paths = {
 close:'M6 6l12 12M6 18L18 6', left:'M14 6l-6 6 6 6', right:'M10 6l6 6-6 6',
 play:'M7 5l11 7L7 19Z', pause:'M9 6v12m6-12v12', check:'M4 12l5 5L20 6',
 send:'M5 12h14m-6-6 6 6-6 6', plus:'M12 5v14M5 12h14',
 layers:'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
 box:'M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5m-9 5v10',
 history:'M3 11a9 9 0 1 1 2 7M3 5v6h6m3-4v6l3 1',
 lights:'M5 4h14M12 4v16M9 20h6M5 7h3m8 0h3',
 bench:'M4 14h16M6 14v6m12-6v6M5 5h14v5H5zM8 10v4m8-4v4',
 tree:'M12 21v-5m-6 0a4 4 0 0 1 0-8 6 6 0 1 1 12 0 4 4 0 0 1 0 8z',
 path:'M8 3 3 21M16 3l5 18M12 5v2m0 4v2m0 4v2',
 spark:'M9 5c0 6-2 8-7 9 5 1 7 2 7 8 1-6 3-7 8-8-5-1-7-3-8-9zM18 2v7m-3.5-3.5h7',
 pin:'M12 22S4 14 4 9a8 8 0 0 1 16 0c0 5-8 13-8 13zm0-10a3 3 0 1 0 0-6 3 3 0 0 0 0 6'
};
const icon = id => `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${id==='pause'?3.6:1.9}" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[id]}"/></svg>`;
const mark = `<svg viewBox="0 0 32 32" aria-hidden="true"><path fill="currentColor" d="M2 9 14 2v9L2 18zm4 12L30 7v9L6 30zM18 27l12-7v4l-12 7z"/></svg>`;
const portrait=i=>`<svg class="portrait b${i}" aria-hidden="true" viewBox="0 0 40 40">
 <path fill="#203148" d="M3 39v-8l8-5h18l8 5v8z"/>
 <path fill="${i===1?'#ff792a':i===2?'#c6e445':'#6894c9'}" d="M9 39V27h22v12z"/>
 <path stroke="#faf8db" stroke-width="3" d="M14 29v10m12-10v10"/>
 <rect x="9" y="10" width="22" height="19" rx="6" fill="${i===1?'#ca895b':i===2?'#ffcf9c':'#e0a67d'}"/>
 <path stroke="#302522" stroke-width="2" stroke-linecap="round" d="M15 18v2m10-2v2m-8 4q3 3 6 0" fill="none"/>
 <rect x="9" y="16" width="22" height="6" rx="3" fill="#203148"/><path stroke="${i===1?'#78ffff':'#96d6fa'}" stroke-width="3" d="M12 19h6m4 0h6"/>
 <path fill="${i?'#ffbb27':'#f8faff'}" d="M6 13C7 4 13 2 20 2s13 2 14 11l3 1v2H3v-2z"/>
 <path fill="none" stroke="${i?'#e48a0e':'#a8c9e3'}" stroke-width="2.4" d="M20 2v9M6 13h28"/>
</svg>`;
// Parse the whole command. An unsupported instruction should never partially build.
export function plan(text) {
 const parts = text.trim().toLowerCase().replace(/[.!…]+$/,'').split(/\s*(?:,|\+|\band\b|\bthen\b)\s*/);
 const result = parts.map(part => {
  const key = part.replace(/^(?:please )?(?:(?:build|make|place|add|plant|create|put down) )?(?:a |an |some |the )?/,'');
  if (/^(?:street ?|spawn )?(?:lights?|lamps?|lamp ?post)$/.test(key)) return 'lights';
  if (/^(?:potted )?tree$/.test(key)) return 'tree';
  if (/^(?:park )?bench$/.test(key)) return 'bench';
  if (/^(?:lighted |lit )?(?:path|walkway)$/.test(key)) return 'path';
 });
 return result.length<=2 && result.every(Boolean) ? result : [];
}
export function readPlan(line) {
 const prefix='server Output CITY_PLAN ';
 if (!line.startsWith(prefix)) return;
 try {
  const item=JSON.parse(line.slice(prefix.length));
  if (item?.id===undefined && (([0,1,2].includes(item?.pins)) || typeof item?.paused==='boolean' || typeof item?.error==='string')) return item;
  if (Number.isSafeInteger(item.id) && item.id>0 && [1,2].includes(item.worker) &&
      Object.hasOwn(recipes,item.kind) && ['building','review','kept','removed'].includes(item.status) &&
      Number.isInteger(item.step) && item.step>=0 && item.step<=4) return item;
 } catch { /* Ignore unrelated or incomplete log entries. */ }
}

// Only the local simulation has the current camera. Send changed viewport coordinates
// at most once per display frame, without running a new script on every mouse move.
const trackCrew=`
local prev={}
local builders={}
local blocked,nextCheck={},{}
local clock=0
local params=RaycastParams.new()
local player=game.Players.LocalPlayer
-- This is a local world GUI. Rook projects it and dispatches button input.
local screen=player:WaitForChild("PlayerGui")
local update=Instance.new("BindableEvent")
update.Name="CrewDetails"
update.Parent=screen
local gui,shown,priorStep,outline,hiddenBadge
local density=1
local function px(x,y) return UDim2.fromOffset(x*density,y*density) end
local rgb=Color3.fromRGB
local white,muted,mint=rgb(249,251,255),rgb(210,224,242),rgb(129,241,190)
local function box(parent,class,x,y,w,h,color,radius)
 local item=Instance.new(class)
 item.Position=px(x,y)
 item.Size=px(w,h)
 item.BorderSizePixel=0
 item.BackgroundColor3=color
 if radius then
  local corner=Instance.new("UICorner")
  corner.CornerRadius=UDim.new(0,radius*density)
  corner.Parent=item
 end
 item.Parent=parent
 return item
end
local function label(parent,x,y,w,h,text,size,color)
 local l=box(parent,"TextLabel",x,y,w,h,white)
 l.BackgroundTransparency=1
 l.TextXAlignment=Enum.TextXAlignment.Left
 l.TextColor3=color
 l.TextSize=math.round(size*density/1.5)
 l.Text=text
 return l
end
update.Event:Connect(function(id,index,progress,title,state,steps,actions,compact,editing,checked,scale,starter,why,kind)
 if hiddenBadge and hiddenBadge.Parent then hiddenBadge.Enabled=true end
 hiddenBadge=nil
 if outline then outline:Destroy() outline=nil end
 if gui then gui:Destroy() gui=nil end
 local opening=shown~=id
 local from=opening and 0 or priorStep
 priorStep=progress or 0
 shown=id
 if id==0 then return end
 local m=builders[index]
 if not m or not m:FindFirstChild("Head") then return end
 density=scale
 hiddenBadge=m.Head:FindFirstChild("CrewStatus")
 if hiddenBadge then hiddenBadge.Enabled=false end
 outline=Instance.new("Highlight")
 outline.Name="CrewHover"
 outline.Adornee=m
 outline.FillTransparency=1
 outline.OutlineColor=rgb(147,153,164)
 outline.OutlineTransparency=0
 outline.DepthMode=Enum.HighlightDepthMode.Occluded
 outline.Parent=m
 local height=compact and 132 or 300
 gui=Instance.new("BillboardGui")
 gui.Name="BuilderTask"
 gui.Adornee=m.Head
 gui.Size=px(242,height+18)
 gui.StudsOffsetWorldSpace=Vector3.new(0,0,0)
 gui.SizeOffset=Vector2.new(0,0.5+32/(height+18))
 gui.AlwaysOnTop=true
 gui.MaxDistance=60
 gui.Active=true
 local shell=box(gui,"Frame",0,18,242,height,rgb(64,68,85),14)
 shell.BackgroundTransparency=0.07
 local function stroke(parent)
  local line=Instance.new("UIStroke")
  line.Color=rgb(196,210,239)
  line.Transparency=0.53
  line.Thickness=1
  line.ApplyStrokeMode=Enum.ApplyStrokeMode.Border
  line.Parent=parent
 end
 stroke(shell)
 local function button(op,text,x,y,w,h,primary)
  local btn=box(shell,"TextButton",x,y,w,h,primary and rgb(88,156,104) or (op=="test" and rgb(94,101,117) or rgb(82,91,108)),8)
  if not primary and op~="close" then stroke(btn) end
  btn.Name=op
  btn.Text=text
  btn.TextSize=math.round(13*density/1.5)
  btn.BackgroundTransparency=op=="close" and 1 or primary and 0 or 0.15
  btn.TextColor3=primary and rgb(16,37,30) or white
  btn.Activated:Connect(function() print("CITY_ACTION "..id.." "..op) end)
 end
 local header=box(shell,"Frame",11,9,220,compact and 28 or 45,rgb(61,69,86),8)
 header.BackgroundTransparency=0.06
 if compact then
  label(header,9,4,170,20,m.Name.."   /   "..state,13,white)
 else
  label(header,9,5,185,19,"Why: "..why[1],13,white)
  label(header,9,22,190,18,why[2],12,muted)
  local tag=box(gui,"Frame",167,1,74,16,rgb(68,73,92),8)
  stroke(tag)
  label(tag,0,0,74,16,starter and "Proactive" or m.Name,10,muted).TextXAlignment=Enum.TextXAlignment.Center
 end
 button("close","×",201,13,23,20,false)
 local top=compact and 42 or 61
 local accent=index==1 and rgb(255,167,65) or rgb(191,236,91)
 box(shell,"Frame",12,top+6,12,10,rgb(29,103,180),2).Rotation=15
 box(shell,"Frame",13,top+7,9,4,accent,1).Rotation=15
 box(shell,"Frame",18,top+10,5,5,rgb(173,82,41),1).Rotation=15
 local heading=label(shell,31,top,200,22,editing and "Replace build" or title,26,white)
 heading.Font=Enum.Font.SourceSansBold
 if editing then
  for i,a in actions do
   button(a[1],a[2],11+((i-1)%2)*112,compact and 67+math.floor((i-1)/2)*21 or 91+math.floor((i-1)/2)*45,107,compact and 19 or 39,false)
  end
  button("back","Back",11,compact and 110 or 263,220,compact and 20 or 28,false)
 else
  if not compact then
   for i,text in steps do
    local y=85+(i-1)*18
    label(shell,11,y,12,20,tostring(i),11,rgb(144,158,180)).TextXAlignment=Enum.TextXAlignment.Center
    label(shell,30,y,197,20,text,12,i<=progress and rgb(216,226,241) or muted)
   end
   local result=progress.." of 4 steps complete"
   if checked=="pass" then result="All parts verified" elseif checked=="fail" then result="Check failed / Try again" end
   label(shell,11,156,220,18,result,11,rgb(155,165,184))
   local thumb=box(shell,"Frame",11,174,53,30,rgb(42,78,110),4)
   box(thumb,"Frame",1,19,51,10,rgb(56,85,61),3)
   local function shape(x,y,w,h,c) box(thumb,"Frame",x,y,w,h,c,1) end
   local wood=rgb(154,91,46)
   if kind=="tree" then
    shape(25,11,4,14,wood)
    box(thumb,"Frame",17,2,20,15,rgb(48,135,65),7)
   elseif kind=="lights" then
    shape(25,6,3,20,rgb(32,39,42))
    shape(13,5,27,3,rgb(32,39,42))
    for _,x in {13,33} do shape(x,8,7,4,rgb(253,186,57)) end
   elseif kind=="bench" then
    shape(10,10,33,6,wood) shape(9,17,35,4,wood)
    for _,x in {13,37} do shape(x,21,3,5,rgb(20,24,33)) end
   else
    for i=1,4 do shape(26-i*4,7+i*5,i*8,4,muted) end
   end
   label(shell,11,207,220,17,m.Name.."   /   "..state,11,rgb(155,165,184))
  end
  local track=box(shell,"Frame",11,compact and 68 or 224,220,3,rgb(118,135,172),2)
  track.Visible=progress<4
  if progress>0 then
   local fill=box(track,"Frame",0,0,220*from/4,3,mint,2)
   game:GetService("TweenService"):Create(fill,TweenInfo.new(0.24),{Size=px(220*progress/4,3)}):Play()
  end
  local review=actions[1] and actions[1][1]=="accept"
  for i,a in actions do
   local x=review and ({11,93,157})[i] or 11+(i-1)*112
   local width=review and ({78,60,74})[i] or 108
   button(a[1],a[2],x,review and (compact and 76 or height-70) or height-37,width,28,a[1]=="accept")
  end
  if review then
   button("test","   Test it",11,compact and 107 or height-37,220,compact and 21 or 28,false)
   local cy=compact and 117 or height-23
   box(shell,"Frame",92,cy-4,1,9,white)
   box(shell,"Frame",92,cy-3,7,1,white).Rotation=32
   box(shell,"Frame",92,cy+2,7,1,white).Rotation=-32
  end
 end
 gui.Parent=screen
 if opening then
  shell.Position=px(0,28)
  shell.BackgroundTransparency=0.55
  game:GetService("TweenService"):Create(shell,TweenInfo.new(0.18,Enum.EasingStyle.Quad,Enum.EasingDirection.Out),
   {Position=px(0,18),BackgroundTransparency=0.07}):Play()
 end
end)
local function project(i,name,c)
 local m=builders[i]
 if not m or not m.Parent then
  local p=game.Players:FindFirstChild(name)
  m=p and p.Character
  builders[i]=m
 end
 if not m then return "-" end
 local head=m:FindFirstChild("Head")
 if not head then return "-" end
 local pos=head.Position
 local h,visible=c:WorldToViewportPoint(pos)
 if not visible or h.Z>60 then return "-" end
 -- Keep the screen position current but bound the cost of visibility tests in large maps.
 if clock>=(nextCheck[i] or 0) then
  local origin=c.CFrame.Position
  params.FilterDescendantsInstances={m,player.Character}
  blocked[i]=workspace:Raycast(origin,pos-origin,params)~=nil
  nextCheck[i]=clock+0.1
 end
 if blocked[i] then return "-" end
 local feet=c:WorldToViewportPoint(pos-Vector3.new(0,4.55,0))
 local badge=c:WorldToViewportPoint(pos+Vector3.new(0,1.72,0))
 return string.format("%.0f %.0f %.0f %.0f",h.X,h.Y,feet.Y,badge.Y)
end
local elapsed=0
game:GetService("RunService").Heartbeat:Connect(function(dt)
 clock+=dt
 elapsed+=dt
 if elapsed<0.016 then return end
 elapsed=0
 local c=workspace.CurrentCamera
 if not c then return end
 for i,name in {"Pip","Reef"} do
  local value=project(i,name,c)
  if value~=prev[i] then
   prev[i]=value
   print("CITY_ANCHOR "..i.." "..value)
  end
 end
end)`;

export function planner(worker,ready) {
 const css=document.createElement('link');
 css.rel='stylesheet'; css.href=new URL('./planner.css',import.meta.url);
 document.head.append(css);
 const root=document.createElement('div');
 root.id='planner';
 root.classList.toggle('folded',matchMedia('(max-width: 720px)').matches);
 root.innerHTML=`
  <aside aria-label="Waypoint planner">
   <header>${mark}<strong>WAYPOINT</strong><span>Local</span></header>
   <section class="project">
    <h2>Clearview ${icon('pin')}</h2>
    <div class="events"></div>
   </section>
   <section class="crew">
    <nav><button data-do="workers">Workers <span>2</span></button><button data-do="builds">Builds <span>0</span></button></nav>
    <div class="roster"></div>
    <section class="task" aria-label="Selected build" hidden></section>
    <div class="controls">
     <div class="architect">${portrait(0)}<div><b>Alma / Architect</b><small class="count"></small></div></div>
     <button data-do="all"></button>
    </div>
   </section>
   <footer><div>${mark}</div><div><b>Local session</b><small>Builds reset on reload</small></div></footer>
  </aside>
  <button data-do="toggle" aria-label="Toggle planner"></button>
  <form aria-label="Assign a build">
   <button type="button" class="emblem" aria-label="Move command bar" title="Drag to move / Double-click to reset / Arrow keys to adjust">${mark}</button>
   <output role="status"></output>
   <div class="agent-feed" hidden>
    <button type="button" aria-expanded="true" aria-controls="agent-steps">${icon('spark')}<span role="status"></span>${icon('right')}</button>
    <div id="agent-steps" role="list" aria-label="Model activity"></div>
   </div>
   <div class="prompt"><input aria-label="Build command" placeholder="Build a bench and a tree…" maxlength="100" autocomplete="off"><button class="go" aria-label="Assign build">${icon('send')}</button></div>
   <div class="sites" hidden><span role="status"></span><button type="button" data-do="clear">Clear</button></div>
   <div class="tools"><div class="modes">
    <button type="button" data-do="point" data-sites="1" aria-pressed="false" title="Choose one location (Q)">${icon('pin')} Point <kbd>Q</kbd></button>
    <button type="button" data-do="many" data-sites="2" aria-pressed="false" title="Choose two locations (M)">${icon('layers')} Many <kbd>M</kbd></button>
   </div><button type="button" data-do="menu" aria-label="Builds" title="Builds" aria-expanded="false">${icon('plus')}</button>
    <button type="button" class="ai" aria-pressed="false" title="Alma / On-device AI">AI</button>
   <button class="immerse" type="button" title="Immersive mode / F8. Esc to return" aria-label="Hide editor (F8)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6"/></svg></button><select aria-label="Assign to"><option value="0">Auto assign</option><option value="1">Pip</option><option value="2">Reef</option></select>
   </div>
   <div class="options" hidden></div>
  </form>`;
 document.body.append(root);
 moveComposer(root,on=>{if(on)dismiss();if(on&&mode)setMode(0);if(connected)send("badges",on?"hide":"show")});
 const find=s=>root.querySelector(s);
 const input=find('input'), select=find('select'), task=find('.task'), options=find('.options'), output=find('output');
 const jobs=new Map(), events=[];
 let selected, tab='workers', editing, paused=false, connected=false, timer;
 const active=i=>[...jobs.values()].find(j=>j.worker===i && j.status!=='kept');
 const state=j=>!j?'Available':j.status==='kept'?'Accepted':j.status==='review'?'Ready for review':
  paused||j.paused?'Paused':j.activity||'Building';
 const title=j=>recipes[j.kind][0];
 const status=j=>`<small class="${j?.status||'idle'}">${state(j)}${j?.status==='building'?' / '+j.step*25+'%':''}</small>`;
 const choices=op=>Object.keys(recipes).map(k=>`<button type="button" data-do="${op}" data-kind="${k}">${icon(k)} ${recipes[k][0]}</button>`).join('');
 options.innerHTML=choices('pick');
 function notify(message) {
  menu(false);
  clearTimeout(timer);
  output.textContent=message;
  timer=setTimeout(()=>output.textContent='',5000);
 }
 function send(op,value='') {
  if (!ready()||!connected) return notify('Waiting for the local game to start.');
  worker.postMessage({planner:{op,value:String(value)}});
 }
 const canvas=document.querySelector('canvas'), strip=find('.sites');
 let mode=0,pins=0,request=0,picking=false;
 const anchors=new Map();
 let pinned=false,leaveTimer;
 function anchor(i){
  const coords=anchors.get(i);
  if(!coords)return;
  const [x,y,feet,badge]=coords, rect=canvas.getBoundingClientRect();
  const sx=rect.width/canvas.width,sy=rect.height/canvas.height;
  return {x:rect.left+x*sx,y:rect.top+y*sy,bottom:rect.top+feet*sy,
   badge:rect.top+badge*sy,r:Math.max(10,Math.abs(feet-y)*sy*.43),scale:sx};
 }
 function dismiss(){
  enter();
  pinned=false;selected=editing=null;
  hideCard();task.hidden=true;
  if(task.firstChild)task.replaceChildren();
  find('.roster [aria-pressed=true]')?.setAttribute('aria-pressed','false');
 }
 let cardKey='',cardBox;
 function hideCard(){
  if(cardKey)worker.postMessage({server:false,script:'game.Players.LocalPlayer.PlayerGui.CrewDetails:Fire(0)'});
  cardKey='';cardBox=null;delete task.dataset.billboard;
 }
 function positionTask(){
  const job=jobs.get(selected);
  if(!job){dismiss();return}
  const a=job.status!=='kept'&&anchor(job.worker);
  if(!a||a.y<168||a.x<121||a.x>innerWidth-121){
   hideCard();
   if(!pinned){dismiss();return}
   if(root.classList.contains('folded'))opened(true);
   task.hidden=false;
   return;
  }
  task.hidden=true;
  const compact=a.y<332;
  const bottom=a.y-32,w=242,h=compact?132:300;
  cardBox={x:a.x-w/2,y:bottom-h,w,h};
  task.dataset.billboard=JSON.stringify({...cardBox,headX:a.x,headY:a.y,scale:1,checked:job.checked,editing:editing===job.id});
  const edit=editing===job.id,checked=job.checked===undefined?'':job.checked?'pass':'fail';
  const actions=edit?Object.keys(recipes).map(k=>['replace_'+k,recipes[k][0]]):[...task.querySelectorAll('.actions button')].map(b=>[b.dataset.do,b.textContent.trim()]);
  const key=JSON.stringify([job.id,job.step,state(job),actions,compact,edit,checked,a.scale]);
  if(key===cardKey)return;
  cardKey=key;
  // All literals come from the local recipe table and the fixed action labels.
  const lua=value=>Array.isArray(value)?'{'+value.map(lua).join(',')+'}':JSON.stringify(value);
  const reason={lights:['Light the area','with a pair of street lamps.'],tree:['Add greenery','with a potted tree.'],bench:['Add a place to sit','with a park bench.'],path:['Mark the walkway','with illuminated tiles.']}[job.kind];
  const args=[job.id,job.worker,job.step,title(job),state(job),recipes[job.kind].slice(1),actions,compact,edit,checked,1/a.scale,!!job.starter,reason,job.kind];
  worker.postMessage({server:false,script:'game.Players.LocalPlayer.PlayerGui.CrewDetails:Fire('+args.map(lua).join(',')+')'});
 }
 function overCard(e){
  if(!cardBox)return false;
  const {x,y,w,h}=cardBox;
  return e.clientX>=x&&e.clientX<=x+w&&e.clientY>=y&&e.clientY<=y+h+12;
 }
 function underPointer(e){
  if(mode||document.pointerLockElement||document.body.classList.contains('immersive'))return;
  for(const i of [1,2]){
   const job=active(i),a=anchor(i);
   if(!job||!a)continue;
   const dx=Math.abs(e.clientX-a.x);
   if((dx<a.r&&e.clientY>=a.y-a.r*.6&&e.clientY<=a.bottom)||
      (dx<95*a.scale&&Math.abs(e.clientY-a.badge)<18*a.scale))return job;
  }
 }
 function leave(){
  if(!pinned&&selected&&!leaveTimer)leaveTimer=setTimeout(()=>{
   leaveTimer=null;
   if(!pinned&&!task.matches(':hover')&&!task.contains(document.activeElement))dismiss();
  },320);
 }
 function enter(){
  clearTimeout(leaveTimer);leaveTimer=null;
 }
 task.addEventListener('pointerenter',enter);
 task.addEventListener('pointerleave',leave);
 task.addEventListener('focusout',leave);
 canvas.addEventListener('pointerleave',leave);
 canvas.addEventListener('pointermove',e=>{
  if(overCard(e)){enter();return}
  if(pinned||e.buttons||e.pointerType==='touch')return;
  const j=underPointer(e);
  if(!j)return leave();
  enter();
  if(selected!==j.id){selected=j.id;editing=null;render()}
 });
 canvas.addEventListener('click',e=>{
  if(overCard(e))return;
  const j=underPointer(e);
  if(!j)return dismiss();
  enter();pinned=true;selected=j.id;editing=null;render();
 });
 window.addEventListener('resize',()=>{if(selected)positionTask()});
 function showSites(){
  canvas.classList.toggle('pointing',mode>pins);
  for(const b of root.querySelectorAll('[data-sites]'))b.setAttribute('aria-pressed',String(mode===+b.dataset.sites));
  strip.hidden=!mode;
  strip.querySelector('span').textContent=picking?'Checking surface…':pins===mode?
   (pins===2?'2 points / One build per point':'1 point selected'):'Click a surface / '+pins+'/'+mode;
 }
 function setMode(next){
  if(next&&(!connected||!ready()))return notify('Waiting for the local game to start.');
  dismiss();
  if(pins||picking)send('clearPins');
  request++;picking=false;pins=0;mode=next;
  output.textContent='';menu(false);showSites();
 }
 window.addEventListener('keydown',e=>{
  if(e.ctrlKey||e.altKey||e.metaKey||e.repeat||document.body.classList.contains('immersive'))return;
  if(e.key==='Escape'&&selected)dismiss();
  if(e.key==='Escape'&&mode){setMode(0);return}
  if(e.target.closest?.('input,textarea,select,[contenteditable]'))return;
  const next={KeyQ:1,KeyM:2}[e.code];
  if(!next)return;
  e.preventDefault();e.stopImmediatePropagation();setMode(mode===next?0:next);
 },true);
 let captured;
 canvas.addEventListener('pointerdown',e=>{
  if(!e.isPrimary||e.button!==0||mode<=pins||document.pointerLockElement)return;
  e.preventDefault();e.stopImmediatePropagation();
  captured=e.pointerId;canvas.setPointerCapture(captured);
  if(picking)return;
  picking=true;output.textContent='';showSites();
  const box=canvas.getBoundingClientRect();
  const x=Math.round((e.clientX-box.left)*canvas.width/box.width);
  const y=Math.round((e.clientY-box.top)*canvas.height/box.height);
  const id=++request;
  // Cast on the client that owns this camera. Only finite canvas coordinates enter Luau.
  worker.postMessage({server:false,script:`
   local ray=workspace.CurrentCamera:ViewportPointToRay(${x},${y})
   local params=RaycastParams.new()
   local ignore={}
   for _,p in game.Players:GetPlayers() do if p.Character then table.insert(ignore,p.Character) end end
   params.FilterDescendantsInstances=ignore
   local hit=workspace:Raycast(ray.Origin,ray.Direction*1000,params)
   print("CITY_POINT ${id} "..(hit and hit.Normal.Y>=0.85 and string.format("%.4f %.4f %.4f",hit.Position.X,hit.Position.Y,hit.Position.Z) or "miss"))
  `});
  setTimeout(()=>{if(request===id&&picking){request++;picking=false;showSites();notify('Try another surface.')}},5000);
 },true);
 for(const event of ['pointerup','pointercancel'])canvas.addEventListener(event,e=>{
  if(e.pointerId===captured){captured=null;e.stopImmediatePropagation()}
 },true);
 function opened(expand) {
  root.classList.toggle('folded',!expand);
  const toggle=find('[data-do=toggle]');
  toggle.innerHTML=expand?icon('left'):mark+icon('right');
  toggle.setAttribute('aria-expanded',String(expand));
 }
 function menu(show) {
  if (show) output.textContent='';
  options.hidden=!show;
  find('[data-do=menu]').setAttribute('aria-expanded',String(show));
 }
 function render() {
  const builds=[...jobs.values()].reverse(), kept=builds.filter(j=>j.status==='kept');
  find('.events').innerHTML=events.slice(0,3).map(e=>`<div>${icon(e.icon)}<span>${e.text}</span></div>`).join('')+
   (events.length<3?`<div>${icon('layers')}${connected?'Session started':'Connecting to game…'}</div>`:'');
  find('[data-do=builds] span').textContent=kept.length;
  for (const b of root.querySelectorAll('nav button')) b.setAttribute('aria-pressed',String(b.dataset.do===tab));
  const row=(i,j)=>`<button data-do="select" data-index="${i}" data-id="${j?.id||0}" aria-pressed="${!!j&&selected===j.id}">
   ${portrait(i)}<div><b>${j?title(j):names[i]}</b>${status(j)}</div>${j?`<span>${names[i]}</span>`:icon('plus')}</button>`;
  find('.roster').innerHTML=tab==='workers'?
   `<h3>${icon('spark')} Build crew</h3>`+[1,2].map(i=>row(i,active(i))).join(''):
   kept.map(j=>row(j.worker,j)).join('')||'<p>Accepted builds appear here.</p>';
  if(!stream)input.placeholder=active(1)||active(2)?'Build a park bench…':'Build a bench and a tree…';
  const busy=builds.filter(j=>j.status==='building'&&!j.paused&&!paused).length;
  find('.count').textContent=paused?'Workers paused':busy+' of 2 building';
  find('[data-do=all]').innerHTML=paused?icon('play')+' Resume all':icon('pause')+' Pause all';
  const j=jobs.get(selected);
  task.hidden=!j;
  if (!j) return dismiss();
  const reviewing=j.status==='review', held=j.paused||paused;
  const actions=editing===j.id?`<div class="choices">${choices('replace')}</div><button data-do="back">Cancel edit</button>`:
   reviewing?`<div class="actions"><button class="accept" data-do="accept">Accept</button><button data-do="edit">Edit</button><button data-do="remove">Reject</button></div>`:
   j.status==='kept'?'<button data-do="remove">Remove build</button>':
   `<div class="actions"><button data-do="${paused?'all':held?'resume':'pause'}">${icon(held?'play':'pause')} ${paused?'Resume all':held?'Resume':'Pause'}</button><button data-do="remove">Cancel</button></div>`;
  task.innerHTML=`
   <div class="by">${portrait(j.worker)} ${names[j.worker]}  ${state(j)}<button data-do="close" aria-label="Close build details">${icon('close')}</button></div>
   <h2>${icon(j.kind)}${title(j)}</h2>
   <ol>${recipes[j.kind].slice(1).map((text,k)=>`<li class="${k<j.step?'done':k===j.step?'current':''}"><span>${k<j.step?icon('check'):k+1}</span>${text}</li>`).join('')}</ol>
   <div class="bar"><div style="width:${j.step*25}%"></div></div>
   <div class="progress"><span>${editing===j.id?'Replace at this site':j.step+' of 4 steps'}</span>${j.step*25}%</div>
   ${actions}`;
  positionTask();
 }
 root.addEventListener('click',event=>{
  const button=event.target.closest('button[data-do]');
  if (!button) return;
  const {do:op,index,id,kind}=button.dataset;
  menu(op==='menu' && options.hidden);
  switch(op) {
   case 'clear': setMode(0);return;
   case 'point': case 'many': setMode(mode===+button.dataset.sites?0:+button.dataset.sites);return;
   case 'toggle': dismiss();opened(root.classList.contains('folded')); return;
   case 'menu': return;
   case 'pick': input.value=recipes[kind][0]; input.focus(); return;
   case 'workers': case 'builds': dismiss();tab=op; break;
   case 'all': send(paused?'resumeAll':'pauseAll'); return;
   case 'select':
    if (+id) { enter();pinned=true;selected=+id; editing=null; }
    else { select.value=index; input.focus(); menu(true); return; }
    break;
   case 'close': dismiss();return;
   case 'edit': pinned=true;editing=selected; break;
   case 'back': editing=null; break;
   case 'replace': send('edit',selected+' '+kind); return;
   default: send(op,selected); return;
  }
  render();
 });
 const ai=find('.ai'), summary=find('footer b'), detail=find('footer small');
 const feed=find('.agent-feed'), expand=find('.agent-feed button'), headline=find('.agent-feed span'), steps=find('#agent-steps');
 expand.onclick=()=>{
  steps.hidden=!steps.hidden;
  expand.setAttribute('aria-expanded',String(!steps.hidden));
 };
 function showActivity(calls=[],message=''){
  const current=calls.filter(c=>c.current).reverse();
  const running=current.filter(c=>c.actual===undefined);
  const failed=current.some(c=>c.ok===false);
  feed.classList.toggle('running',!message&&!!running.length);
  headline.textContent=message||(running.length?running.map(c=>c.role).join(' + ')+(running[0].role==='Alma'?' / Planning…':' / Choosing recipes…'):
   failed?'Plan incomplete':current.length?'Latest plan':'On-device AI / Ready');
  expand.disabled=!current.length;
  steps.replaceChildren();
  for(const c of current){
   const row=document.createElement('div');
   row.setAttribute('role','listitem');
   row.className=c.actual===undefined?'working':c.ok?'done':'failed';
   row.innerHTML=portrait(Math.max(0,names.indexOf(c.role)))+'<div><b></b><small></small></div><span></span>';
   const result=c.actual===undefined?(c.role==='Alma'?'Splitting request…':'Choosing recipe…'):
    !c.ok?'No result':c.role==='Alma'?c.count+' order'+(c.count===1?'':'s'):recipes[c.recipe]?.[0];
   row.querySelector('b').textContent=c.role+' / '+result;
   const order=row.querySelector('small');
   order.textContent=c.order||'';
   order.title=order.textContent;
   row.querySelector('span').textContent=c.ms==null?'…':c.ms+' ms';
   steps.append(row);
  }
 }
 let stream, pending;
 ai.onclick=()=>{
  if(stream){
   stream.close();stream=null;
   feed.hidden=true;steps.replaceChildren();
   pending?.abort();
   ai.setAttribute('aria-pressed','false');
   summary.textContent='Local session';detail.textContent='Builds reset on reload';
   input.placeholder='Build a bench and a tree…';
   return;
  }
  ai.setAttribute('aria-pressed','true');
  input.placeholder='Ask Alma what to build…';
  summary.textContent='Alma / On device';detail.textContent='Connecting…';
  feed.hidden=false;showActivity([],'Connecting to AI…');
  stream=new EventSource('/api/hud');
  stream.onerror=()=>{detail.textContent='Turn AI off for local builds';showActivity([],'AI offline')};
  stream.onmessage=e=>{
   const hud=JSON.parse(e.data);
   showActivity(hud?.calls,hud?.killed?'AI stopped':'');
   const running=hud?.calls.filter(c=>c.current&&c.actual===undefined).map(c=>c.role);
   const last=hud?.calls[0];
   summary.textContent=hud?.killed?'AI stopped':running?.length?running.join(' + ')+' / Planning':'Alma / On device';
   detail.textContent='$'+((hud?.spent||0)/1e6).toFixed(2)+' / $5'+(last?.ms!=null?' / '+last.role+' '+last.ms+' ms':'');
  };
 };
 const available=()=>(+select.value?[+select.value]:[1,2]).filter(i=>!active(i));
 find('form').onsubmit=async e=>{
  e.preventDefault();
  menu(false);
  if(pending)return;
  const prompt=input.value.trim();
  if(!prompt)return menu(true);
  if(!connected||!ready())return notify('Waiting for the local game to start.');
  if(mode&&pins!==mode)return notify('Choose '+mode+' location'+(mode===1?'':'s')+' first.');
  const slots=available();
  if(!slots.length||mode===2&&slots.length<2)return notify('Free a builder or select Auto assign.');
  let kinds;
  if(stream){
   const snapshot=[mode,pins,request,select.value,input.value];
   pending=new AbortController();
   find('.go').disabled=true;
   showActivity([],'Requesting a plan…');
   try {
    const reply=await fetch('/api/turn',{method:'POST',headers:{'Content-Type':'application/json'},
      body:JSON.stringify({prompt,slots,sites:mode}),signal:AbortSignal.any([pending.signal,AbortSignal.timeout(60000)])});
    if(reply.status===422){headline.textContent='More builders or locations needed';return notify('Choose enough free builders and locations.')}
    if(!reply.ok)throw Error();
    kinds=(await reply.json()).kinds;
    if(!Array.isArray(kinds)||!kinds.length||kinds.length>2||!kinds.every(k=>typeof k==='string'&&Object.hasOwn(recipes,k)))throw Error();
    if(pending.signal.aborted||!connected||!ready()||snapshot.some((v,i)=>v!==[mode,pins,request,select.value,input.value][i])||
      slots.slice(0,kinds.length).some(i=>active(i)))return notify('Plan changed. Submit again.');
   }catch{if(!pending.signal.aborted){feed.classList.remove('running');headline.textContent='Plan unavailable'}return notify(pending.signal.aborted?'Plan cancelled.':'No plan applied. Try a different request or turn AI off.')}
   finally{pending=null;find('.go').disabled=false}
  }else kinds=plan(prompt);
  if (!kinds.length) return notify('Try lights, a bench, a tree or a path. Join two with “and”.');
  if(mode===1&&kinds.length>1)return notify('Use Many for two builds.');
  if(mode===2&&kinds.length===1)kinds.push(kinds[0]);
  if(slots.length<kinds.length)return notify('Select Auto assign or free a builder first.');
  if(mode)send('buildAtPins',kinds.map((kind,i)=>slots[i]+' '+kind).join(','));
  else kinds.forEach((kind,i)=>send('assign',slots[i]+' '+kind));
  tab='workers'; input.value=''; select.value='0'; output.textContent='';
  opened(true);
 };
 root.addEventListener('keydown',e=>{
  if (e.key==='Escape') { menu(false); input.blur(); }
 });
 opened(!root.classList.contains('folded'));
 render();
 return (lines=[])=>{
  let changed=false;
  for(const line of lines) {
   const action=line.match(/^client Output CITY_ACTION (\d+) (accept|edit|remove|close|pause|resume|all|back|test|replace_(?:tree|lights|bench|path))$/);
   if(action&&Number(action[1])===selected){
    if(action[2]==='test'){send('test',selected);continue}
    if(action[2].startsWith('replace_')){task.querySelector('[data-kind="'+action[2].slice(8)+'"]')?.click();continue}
    task.querySelector('[data-do="'+action[2]+'"]')?.click();
    continue;
   }
   const loc=line.match(/^client Output CITY_ANCHOR ([12]) (-|-?\d+ -?\d+ -?\d+ -?\d+)$/);
   if(loc){
    const i=Number(loc[1]);
    if(loc[2]==='-')anchors.delete(i);else anchors.set(i,loc[2].split(' ').map(Number));
    if(jobs.get(selected)?.worker===i)positionTask();
    continue;
   }
   const hit=line.match(/^client Output CITY_POINT (\d+) (.+)$/);
   if(hit&&picking&&+hit[1]===request){
    if(/^-?[\d.]+ -?[\d.]+ -?[\d.]+$/.test(hit[2]))send('pin',hit[2]);
    else {picking=false;showSites();notify('Choose flat ground in the world.')}
    continue;
   }
   const activity=line.match(/^server Output CITY_STATE (\d+) (Walking|Building|Planning|Blocked|Respawning|Paused|Review)$/);
   if(activity){
    const job=jobs.get(Number(activity[1]));
    if(job){job.activity=activity[2];changed=true}
    continue;
   }
   const j=readPlan(line);
   if (!j) continue;
   if(j.pins!==undefined){
    if(j.pins===0&&mode&&!pins)continue;
    pins=j.pins;picking=false;
    if(!pins)mode=0;
    showSites();
    continue;
   }
   if (j.error) { picking=false;showSites();notify(j.error); continue; }
   changed=true;
   if (!j.id) {
    if(!connected)worker.postMessage({server:false,script:trackCrew});
    if (!connected && document.body.classList.contains('immersive')) worker.postMessage({planner:{op:'badges',value:'hide'}});
    if(!connected){
     connected=true;
     const resizeBadge=()=>worker.postMessage({planner:{op:"badgeScale",value:String(canvas.width/Math.max(1,canvas.clientWidth))}});
     resizeBadge();
     new ResizeObserver(resizeBadge).observe(canvas);
    }
    paused=j.paused; continue; }
   const before=jobs.get(j.id);
   if(before)j.activity=before.activity;
   if (j.status==='removed') jobs.delete(j.id);
   else jobs.set(j.id,j);
   if (!before || before.status!==j.status) {
    const verb={building:'Started',review:'Review',kept:'Accepted',removed:'Removed'}[j.status];
    events.unshift({icon:j.kind,text:verb+' / '+title(j)});
    events.length=Math.min(3,events.length);
   }

   if (selected===j.id && ['kept','removed'].includes(j.status)) {
    dismiss();
   }
  }
  if (changed) render();
 };
}

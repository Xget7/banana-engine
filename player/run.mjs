import {world as fixture} from './world.mjs';
import {opening} from './opening.mjs';
import {inspect,modelResponse} from './model-server.mjs';
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,appendFileSync,mkdirSync,mkdtempSync,rmSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {packageFile,packageIndex,relay,relayStats} from './relay.mjs';
import {sync} from './sync.mjs';
process.chdir(fileURLToPath(new URL('.',import.meta.url)));

const manual=process.argv.includes('--serve');
// Index the installed package tree once per server, bundle common startup
// resources so WASM doesn't block on a separate HTTP round trip per file.
const packageFiles=packageIndex();
const bootFiles=[],hot=[];
let offset=0;
for(const [path,size] of packageFiles){
 if(!/^(fonts\/|ExtraContent\/models\/(DataModelPatch\/DataModelPatch|ServerCoreScripts)\.rbxm|ExtraContent\/LuaPackages\/Packages\/_Index\/BuilderIcons\/BuilderIcons\/(Font\/|BuilderIcons\.json)|PlatformContent\/pc\/textures\/(water\/normal_|studs\.|brdfLUT\.)|avatar\/(characterR15DynamicHeadV2|scripts\/humanoidAnimateR15|animations\/humanoidR15AnimateChildren|heads\/head\.)|textures\/particles\/)/.test(path))continue;
 if(offset+size>40*1024*1024)continue;
 const bytes=packageFile(path);
 if(bytes?.length!==size)continue;
 bootFiles.push(bytes);hot.push([path,offset,size]);offset+=size;
}
const header=Buffer.from(JSON.stringify({files:packageFiles,hot}));
const length=Buffer.alloc(4);length.writeUInt32LE(header.length);
const startup=Buffer.concat([length,header,...bootFiles]);
bootFiles.length=0;
const showOpening=opening(fixture,manual);
const controlPath=process.env.CITY_CONTROL||new URL('../control/proxy.mjs',import.meta.url);
const control=await import(controlPath).catch(()=>null);
const server=createServer((req,res)=>{
 const url=new URL(req.url,origin);
 const path=url.pathname.slice(1)||'index.html';
 // Who may ask: this server under its own name (not another site's name pointed at this machine), and its own
 // page. Another site can send its visitor to the page, as a link does; it gets nothing else, its own requests
 // refused whether the browser names their origin or only says they come from elsewhere.
 const elsewhere=req.headers['sec-fetch-site']==='cross-site',visit=req.headers['sec-fetch-mode']==='navigate'&&path==='index.html';
 if(req.headers.host!==origin.slice(7)||req.headers.origin&&req.headers.origin!==origin||elsewhere&&!visit){res.writeHead(403).end();return}
 if(path==='api/turn'||path==='api/hud'){
   if(!control)return res.writeHead(503).end();
   control.handle(req,res,path,origin).catch(()=>res.destroy());
   return;
 }
 if(path==='result'&&req.method==='POST'){
 let data='';req.on('data',b=>data+=b);req.on('end',()=>{console.log(data);res.end('ok');if(!manual)close(data.includes('"failure"')?1:0)});return}
 const whole=done=>{const parts=[];req.on('data',b=>parts.push(b));req.on('end',()=>done(Buffer.concat(parts)))};
 // A test's page asks here for input the browser itself delivers, as a player's would be (`input` below).
 if(path==='input'&&req.method==='POST'&&!manual){whole(body=>Promise.resolve().then(()=>input(JSON.parse(body))).then(()=>res.end('ok'),e=>res.writeHead(500).end(String(e))));return}
 // What a played page measured (perf.js), a line each time it tells: kept for a session someone plays by hand.
 if(path==='perf'&&req.method==='POST'){whole(body=>{
 if(manual&&body.length<20000){try{const line=JSON.stringify(JSON.parse(body));mkdirSync('../out',{recursive:true});appendFileSync(process.env.PERF||'../out/perf.jsonl',line+'\n')}catch{}}
 res.end('ok')});return}
 if(path==='opening')return showOpening(req,res,whole);
 if(path==='model-inspect')return inspect(req,res);
 if(path==='relay'&&req.method==='POST'){if(modelResponse(req,res))return;whole(body=>relay(req,res,body));return}
 // The place's sync with Roblox: what this server can do, a place pulled by its id, a place file saved back (sync.mjs).
 if(path==='sync'||path.startsWith('sync/')){whole(body=>sync(req,res,url,body));return}
 // The page has no icon; a browser asks for one all the same.
 if(path==='favicon.ico'){res.writeHead(204).end();return}
 if(path==='relay-stats'){res.end(JSON.stringify(relayStats()));return}
 if(path==='packages/boot'){res.writeHead(200,{'content-type':'application/octet-stream','cache-control':'no-store'});res.end(startup);return}
 if(path==='packages/index'){res.setHeader('Content-Type','application/json');res.end(JSON.stringify(packageFiles));return}
 if(path.startsWith('packages/')){
 const bytes=packageFile(decodeURIComponent(path.slice(9)));
 if(!bytes){res.writeHead(404).end();return}
 res.setHeader('Content-Type','application/octet-stream');res.end(bytes);return}
 // What the canvas showed, as a PNG, for a run asked to keep it (?shot): SHOT names the file.
 if(path==='shot'&&req.method==='POST'){
 whole(png=>{writeFileSync(process.env.SHOT||'shot.png',png);res.end('ok')});return}
 if(!['index.html','items.luau','items.js','models.luau','models.js','planner.js','planner.luau','crew-motion.luau','planner.css','worker.js','browser.js','browser.wasm','world','draw.js','draw_bg.wasm','play.js','perf.js','sound.js','prompt.luau','fall.luau','drive.luau','pose.luau','sound.luau','bare.luau','view.luau','probe.luau','skin.luau','probe'].includes(path)){res.writeHead(404).end();return}
 if(process.argv[2]?.includes('bridge')){
 res.setHeader('Cross-Origin-Opener-Policy','same-origin');
 res.setHeader('Cross-Origin-Embedder-Policy','require-corp');
 }
 res.setHeader('Cache-Control','no-store');
 res.setHeader('Cross-Origin-Resource-Policy','same-origin');
 res.setHeader('Content-Security-Policy',"default-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; connect-src 'self'; frame-ancestors 'none'");
 res.setHeader('Content-Type',path.endsWith('css')?'text/css':path.endsWith('js')?'text/javascript':path.endsWith('wasm')?'application/wasm':path.endsWith('html')?'text/html':'application/octet-stream');
 if(path==='browser.wasm')res.setHeader('Content-Encoding','gzip');
 const variant=process.argv[2]||'';
 const binary=variant.includes('compact')?'compact':variant.includes('small')?'small':'browser';
 // `probe` is the script PROBE names, which the page's `oracle` runs in the place while it stands still.
 // SIM names a folder holding another build of the simulation (browser.js, browser.wasm.gz): a build tested before it is published here.
 const sim=process.env.SIM&&binary==='browser'?process.env.SIM+'/':'';
 const file=path==='world'?fixture:path==='probe'?process.env.PROBE:path==='browser.wasm'?sim+binary+'.wasm.gz':path==='browser.js'&&binary==='compact'?'compact.js':path==='browser.js'?sim+path:path;
 try{res.end(readFileSync(file))}catch{res.writeHead(404).end()}
});
// PORT fixes the address, so a page left open keeps working across restarts.
server.listen(+process.env.PORT||0,'127.0.0.1');await new Promise(r=>server.once('listening',r));
const origin='http://127.0.0.1:'+server.address().port;console.log(origin);
let chrome,timer,profile;
// The browser has no use for the key: it is started without it.
const {ROBLOX_OPEN_CLOUD_API_KEY:_,...keyless}=process.env;
// One input event (a method of the DevTools protocol's Input domain and its parameters), sent to the page
// through the browser's debugging port: the browser treats it as the player's own, which an event made by
// the page's script is not. Its own rules then hold as they do for a player: no sound and no held mouse
// before a key or a press.
let debug;
async function input({method,params}){
 // Input, and the window's size: nothing else of the browser is the page's to ask for.
 if(!/^Input\.\w+$/.test(method)&&method!=='Emulation.setDeviceMetricsOverride')throw Error('not an input: '+method);
 debug??=(async()=>{
 const file=process.cwd()+'/'+profile+'/DevToolsActivePort';
 let port;for(let i=0;i<100&&!port;i++){try{port=readFileSync(file,'utf8').split('\n')[0]}catch{await new Promise(r=>setTimeout(r,50))}}
 const pages=await (await fetch('http://127.0.0.1:'+port+'/json/list')).json();
 const socket=new WebSocket(pages.find(page=>page.url.startsWith(origin)).webSocketDebuggerUrl);
 await new Promise((opened,failed)=>{socket.onopen=opened;socket.onerror=failed});
 const waiting=new Map();let last=0;
 socket.onmessage=({data})=>{const answer=JSON.parse(data);waiting.get(answer.id)?.(answer);waiting.delete(answer.id)};
 return (method,params)=>new Promise((done,failed)=>{const id=++last;waiting.set(id,answer=>answer.error?failed(Error(answer.error.message)):done(answer.result));socket.send(JSON.stringify({id,method,params}))});
 })();
 return (await debug)(method,params)}
function close(code){control?.shutdown?.();clearTimeout(timer);process.exitCode=code;server.close();server.closeAllConnections();chrome?.kill()}
process.on('SIGINT',()=>close(130));process.on('SIGTERM',()=>close(143));
if(!manual){
 profile=mkdtempSync('./chrome-');
 chrome=spawn('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless','--window-size=1280,900','--remote-debugging-port=0','--no-first-run','--no-default-browser-check','--disable-background-networking','--disable-sync','--user-data-dir='+process.cwd()+'/'+profile,origin+'/?'+(process.argv[2]||'')],{stdio:['ignore','ignore','inherit'],env:keyless});
 timer=setTimeout(()=>close(2),+process.env.TIMEOUT||60000);
 chrome.once('exit',()=>{rmSync(profile,{recursive:true,force:true,maxRetries:5});if(server.listening)close(3)});
}

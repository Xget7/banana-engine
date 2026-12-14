// A fixed aerial view for Clearview, which has no SpawnLocation.
// Only the temporary runner gets the camera script.
import {appendFileSync,copyFileSync,mkdtempSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';

if(!process.argv[2]) throw Error('Usage: node graphics-clearview.mjs place.rbxl');
const lab=fileURLToPath(new URL('.',import.meta.url));
const dir=mkdtempSync(join(tmpdir(),'rook-clearview-'));
try {
 for(const file of ['run.mjs','relay.mjs','opencloud.mjs','sync.mjs','index.html','worker.js',
  'browser.js','browser.wasm.gz','draw.js','draw_bg.wasm','play.js','perf.js','sound.js','bare.luau']){
  copyFileSync(join(lab,file),join(dir,file));
 }
 appendFileSync(join(dir,'bare.luau'),`
local function cityCamera()
 local c=workspace.CurrentCamera
 c.CameraType=Enum.CameraType.Scriptable
 c.CFrame=CFrame.lookAt(Vector3.new(320,840,3260),Vector3.new(320,410,2500))
end
cityCamera()
game:GetService("RunService").RenderStepped:Connect(cityCamera)
`);
 const shot=join(dir,'city.png');
 const run=spawnSync(process.execPath,['run.mjs','play-paced-look-shot&steps=1800'],{
  cwd:dir,encoding:'utf8',maxBuffer:1<<28,env:{...process.env,WORLD:resolve(process.argv[2]),
  RELAY_CACHE:resolve(process.env.RELAY_CACHE||join(lab,'../out/relay-cache')),TIMEOUT:'300000',SHOT:shot}
 });
 const at=run.stdout.indexOf('{');
 if(run.status!==0||at<0) throw Error(run.error?.message||run.stdout.slice(-500)||run.stderr.slice(-500));
 const j=JSON.parse(run.stdout.slice(at));
 if(j.failure||j.diagnostics?.length) throw Error(j.failure||j.diagnostics.join('\n'));
 const output=mkdtempSync(join(tmpdir(),'clearview-result-'));
 copyFileSync(shot,join(output,'city.png'));
 console.log(JSON.stringify({output,canvas:j.canvas.slice(0,2),startupToSubmitMs:j.initial.startupToSubmitMs,
  frames:j.n,elapsedMs:j.elapsed,averageFps:1000*(j.n-1)/j.elapsed,steps:j.steps,
  lastAssetRequestStep:j.loadedAt,lastFrame:j.scene.slice(j.scene.lastIndexOf(' parts '))},null,2));
} finally {rmSync(dir,{recursive:true,force:true})}

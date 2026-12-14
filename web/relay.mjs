// The lab server's content side. Two things, both read by the tab's simulation worker:
// - Roblox's client packages (fonts, textures, the avatar's files) as plain files, from a folder
//   Rook's own downloader filled on this machine. The tab mounts the list and reads a file when asked.
// - Web requests forwarded to Roblox's hosts, since a page can't call them itself (no CORS) and
//   must never hold a credential. Only Roblox's hosts are reachable, and answers to GET are kept on disk.
// The Open Cloud key, if this machine has one, is read from ROBLOX_OPEN_CLOUD_API_KEY here and goes
// to Roblox's Open Cloud host only: the tab never sees it.
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readdirSync,readFileSync,statSync,writeFileSync} from 'node:fs';
import {homedir} from 'node:os';
import {join,resolve,sep} from 'node:path';
import {machineKey,sendable} from './opencloud.mjs';

const packages=resolve(process.env.ROBLOX_PACKAGES||join(homedir(),'Library/Application Support/Rook/content/packages'));
const kept=resolve(process.env.RELAY_CACHE||'../out/relay-cache');
// A key that cannot go in a header is not this machine's key: said once, and never shown.
let unusable;
const key=()=>{
 const found=machineKey();
 if(!found||sendable(found))return found;
 if(unusable!==found){unusable=found;console.error('[relay] ROBLOX_OPEN_CLOUD_API_KEY holds a character no key has (a space or a line break, as a rule): it is not used.')}
 return ''};
// Which key an answer was given with, without keeping the key: a few digits of its hash, or nothing for none.
const keyed=()=>key()&&createHash('sha256').update(key()).digest('hex').slice(0,8);
const roblox=host=>/(^|\.)(roblox\.com|rbxcdn\.com)$/.test(host);
// Rook's anonymous asset request, and the Open Cloud one its key upgrade makes for a refused asset.
const anonymous=/^https:\/\/assetdelivery\.roblox\.com\/v2\/assetId\/(\d+(?:\/version\/\d+)?)$/;
const openCloud='https://apis.roblox.com/asset-delivery-api/v1/assetId/';
// Not the upstream's to pass on: the body here is already decoded and whole.
const dropped=new Set(['content-encoding','content-length','transfer-encoding','connection','set-cookie','keep-alive']);

/** Every file under the packages folder as [path, bytes], paths with forward slashes. */
export function packageIndex(){
 const out=[];
 const walk=(dir,prefix)=>{
 for(const entry of readdirSync(dir,{withFileTypes:true})){
 const at=join(dir,entry.name),name=prefix+entry.name;
 if(entry.isDirectory())walk(at,name+'/');
 else if(entry.isFile())out.push([name,statSync(at).size]);
 }
 };
 if(existsSync(packages))walk(packages,'');
 return out;
}

/** A package file's bytes, or nothing for a path outside the folder or not there. */
export function packageFile(path){
 const at=resolve(packages,path);
 if(!at.startsWith(packages+sep))return;
 try{return readFileSync(at)}catch{}
}

const assetTtl=24*60*60*1000;
// What Roblox's API says of a user (who they are, what their avatar wears) changes when they change it:
// an answer stands for minutes, so a new look on Roblox is the look in the tab at the next load.
const apiTtl=10*60*1000;
const cdn=host=>/(^|\.)rbxcdn\.com$/.test(host);
// How long Roblox's refusal of an asset stands: long enough that a place's refused files cost one
// trip each per session, short enough that an asset made public shows up the same day. With a key
// it stands for minutes, so a key given its missing permission works without a wait.
const refusalTtl=()=>key()?5*60*1000:60*60*1000;
// Roblox's CDN names a file by its hash and signs the link in the query, so the path alone names the bytes.
const fileFor=url=>join(kept,createHash('sha256').update(cdn(url.hostname)?url.origin+url.pathname:url.href).digest('hex'));
/** Where an asset delivery answer says the bytes are: the legacy API's `locations`, Open Cloud's `location`. */
function located(body){
 try{
 const json=JSON.parse(body);
 return json.location||(json.locations?.find(l=>l.assetFormat==='source')||json.locations?.[0])?.location;
 }catch{}
}

/** Whether an asset delivery answer is Roblox saying no (a 200 with `errors` in it, as a rule), not asking to wait or failing. */
function refused(answer){
 const temporary=code=>code===429||code>=500;
 if(temporary(answer.status))return false;
 try{
 const errors=JSON.parse(answer.body).errors;
 return Array.isArray(errors)&&errors.length>0&&!errors.some(e=>temporary(e.code));
 }catch{return false}
}

const stats={forwarded:0,fromDisk:0,refused:0,upgraded:0,turnedDown:0,stale:0};
export const relayStats=()=>({...stats});
// Open Cloud said no to a request made with the key: counted, and said once for each reason, never with the key.
const told=new Set();
function turnedDown(answer){
 stats.turnedDown++;
 let why='HTTP '+answer.status;
 try{const json=JSON.parse(answer.body);why+=' '+String(json.message||json.errors?.[0]?.message||'').slice(0,200)}catch{}
 if(told.has(why))return;
 told.add(why);
 console.error('[relay] Roblox turned down a request made with the Open Cloud key ('+why.trim()+'). The key needs the legacy-asset:manage permission.');
}

/**
 * One request to Roblox, and its answer. Sent on to another address (a redirect), it goes there only when that is
 * one of Roblox's hosts over https: `fetch` alone would go to any host, this machine's own among them.
 * A request made with the key is not sent on at all, since the key would go along: its answer is the redirect.
 */
async function ask(url,method,headers,body){
 for(let hops=0;;hops++){
 const answer=await fetch(url,{method,headers,body:body.length?body:undefined,redirect:'manual',signal:AbortSignal.timeout(60000)});
 const on=answer.status>=300&&answer.status<400&&answer.headers.get('location');
 if(!on||'x-api-key' in headers){
 const kept=[...answer.headers].filter(([name])=>!dropped.has(name));
 return {status:answer.status,headers:kept,body:Buffer.from(await answer.arrayBuffer())};
 }
 if(hops===5)throw Error('sent on from address to address without end');
 url=new URL(on,url);
 if(url.protocol!=='https:')throw Error('sent on to an address that is not https: '+url.origin);
 if(!roblox(url.hostname))throw Error('sent on to what is not a Roblox host: '+url.hostname);
 // As a browser does: after a 303, or a POST's 301 or 302, the new address is asked with GET and no body.
 if(answer.status===303||method==='POST'&&(answer.status===301||answer.status===302)){method='GET';body=Buffer.alloc(0)}
 }
}

/** Forward one request (its target and headers in `x-relay-*`) and answer as the far host did. */
export async function relay(req,res,body){
 // The reason goes in a header: what does not fit one is left out of it.
 const fail=(status,why)=>{stats.refused++;res.writeHead(status,{'x-relay-error':String(why).replace(/[^\x20-\x7e]/g,'?').slice(0,300)}).end()};
 let url;
 try{url=new URL(req.headers['x-relay-url'])}catch{return fail(400,'no target')}
 if(url.protocol!=='https:'||!roblox(url.hostname))return fail(403,'not a Roblox host: '+url.hostname);
 const method=(req.headers['x-relay-method']||'GET').toUpperCase();
 const headers={'user-agent':'Mozilla/5.0 (compatible; asset-relay)'};
 for(const [name,value] of Object.entries(req.headers))if(name.startsWith('x-relay-h-'))headers[name.slice(10)]=value;
 // The tab holds no credential, so one in its request is a bug: drop it.
 delete headers['x-api-key'];delete headers.cookie;delete headers.authorization;
 const cacheable=method==='GET';
 const file=fileFor(url);
 const send=answer=>res.writeHead(answer.status,{...Object.fromEntries(answer.headers),'x-relay':'1','content-type':'application/octet-stream'}).end(answer.body);
 const asset=url.href.match(anonymous);
 let saved;
 if(cacheable&&existsSync(file)){
 saved={...JSON.parse(readFileSync(file+'.json','utf8')),body:readFileSync(file)};
 // A file on the CDN is named by its hash: it stands for good.
 // An asset's stored answer stands for a day, and only while the file it points at is here too
 // (its signed link has gone stale by then, but the file is read from disk by its path).
 // A refusal stands for a while (`refusalTtl`), and only while this machine has the key it was given with.
 // Any other answer is the API's about something that changes: it stands for minutes (`apiTtl`).
 const age=Date.now()-saved.at,where=located(saved.body);
 const stands=asset?(where?age<assetTtl&&existsSync(fileFor(new URL(where))):age<refusalTtl()&&(saved.keyed||'')===keyed()):cdn(url.hostname)||age<apiTtl;
 if(stands){stats.fromDisk++;return send(saved)}
 }
 // Roblox can't be reached, or is busy: what the API said last stands, rather than nothing.
 const late=saved&&!asset&&!cdn(url.hostname);
 try{
 let answer=await ask(url,method,headers,body);
 if(late&&(answer.status===429||answer.status>=500)){stats.stale++;return send(saved)}
 // A refusal has no location. With a key here, ask Open Cloud as Rook does with a key of its own.
 if(asset&&key()&&!located(answer.body)){
 const upgraded=await ask(openCloud+asset[1],'GET',{...headers,'x-api-key':key()},Buffer.alloc(0));
 if(upgraded.status===200){answer=upgraded;stats.upgraded++}
 else turnedDown(upgraded);
 }
 stats.forwarded++;
 // Kept: a file, an asset's location, and Roblox's refusal of an asset (not a failure on the way to it).
 const refusal=asset&&!located(answer.body)&&refused(answer);
 if(cacheable&&(refusal||answer.status===200&&(!asset||located(answer.body)))){
 mkdirSync(kept,{recursive:true});
 writeFileSync(file,answer.body);writeFileSync(file+'.json',JSON.stringify({status:answer.status,headers:answer.headers,at:Date.now(),keyed:keyed()}));
 }
 send(answer);
 }catch(e){
 if(late){stats.stale++;return send(saved)}
 fail(502,String(e.cause?.message||e.message||e))}
}

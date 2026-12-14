// The lab server's side of a place's sync with Roblox, for the tab: it pulls a place by its id and saves a place
// file back as a new version, through Open Cloud (opencloud.mjs) with the key this machine has.
// The key is read from ROBLOX_OPEN_CLOUD_API_KEY, as the relay reads it; the tab never sees it.
// A save goes to the place ROBLOX_PLACE_ID names and to no other: whoever starts the server chooses what it may
// change on Roblox, and a page cannot choose again.
import {machineKey,openCloud,placeFormat,OpenCloudError} from './opencloud.mjs';

/** This machine's Open Cloud key: ROBLOX_OPEN_CLOUD_API_KEY. */
export const key=machineKey;
const numbered=name=>/^\d+$/.test(process.env[name]||'')?process.env[name]:undefined;
/** The place this machine's sync is for, and its universe: ROBLOX_PLACE_ID and ROBLOX_UNIVERSE_ID. */
export const target=()=>({placeId:numbered('ROBLOX_PLACE_ID'),universeId:numbered('ROBLOX_UNIVERSE_ID')});
const noKey='This server has no Open Cloud key: start it with ROBLOX_OPEN_CLOUD_API_KEY set.';

/**
 * Answer one of the tab's sync requests: `sync` (what this server can do), `sync/place` (pull), `sync/save` (save).
 * `client` is passed on to the Open Cloud client: a test's way to not wait.
 */
export async function sync(req,res,url,body,client={}){
 const say=(status,data)=>res.writeHead(status,{'content-type':'application/json','cache-control':'no-store'}).end(JSON.stringify(data));
 const {placeId}=target();
 const path=url.pathname.slice(1);
 try{
  if(path==='sync')return say(200,{key:Boolean(key()),save:Boolean(key()&&placeId),...(placeId&&{placeId})});
  if(path==='sync/place'){
   const id=url.searchParams.get('id')??placeId;
   if(!/^\d+$/.test(id||''))return say(400,{error:'A place is asked for by its id, a number.'});
   if(!key())return say(503,{error:noKey});
   const {bytes}=await openCloud({key:key(),...client}).place(id);
   return res.writeHead(200,{'content-type':'application/octet-stream','cache-control':'no-store'}).end(bytes);
  }
  if(path==='sync/save'){
   if(req.method!=='POST')return say(405,{error:'A save is a POST.'});
   if(!key())return say(503,{error:noKey});
   if(!placeId)return say(503,{error:'This server names no place to save to: start it with ROBLOX_PLACE_ID set.'});
   if(!placeFormat(body))return say(400,{error:'What was sent is not a place file.'});
   const saved=await openCloud({key:key(),...client}).save({placeId,bytes:body,publish:url.searchParams.get('publish')==='1'});
   return say(200,{...saved,placeId});
  }
  say(404,{error:'No such sync request.'});
 }catch(e){
  // What Roblox said, for the page to show: `unknown` when a save may have been made all the same.
  // Anything else is this server's own fault.
  if(e instanceof OpenCloudError)return say(502,{error:e.message,...(e.unknown&&{unknown:true})});
  console.error('[sync]',e);
  say(500,{error:'The server failed: '+e.message});
 }
}

// Regression: stale Pd focus must not break Window > Sidebar in the Help catalog.
// Uses the local Chrome test profile created by the WASM cold-start checks.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
const profile=(await readFile('target/wasm-cold-browser-profile.txt','utf8')).trim();
const port=(await readFile(`${profile}/DevToolsActivePort`,'utf8')).split('\n')[0];
const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page=pages.find(p=>p.url.startsWith(process.argv[2]??'http://127.0.0.1:57654/'));
assert(page,'Local WASM test tab must be open');
const socket=new WebSocket(page.webSocketDebuggerUrl);await new Promise(r=>socket.onopen=r);
let id=0;const pending=new Map();
socket.onmessage=e=>{const m=JSON.parse(e.data),p=pending.get(m.id);if(p){pending.delete(m.id);m.error?p.reject(m.error):p.resolve(m.result);}};
const call=(method,params={})=>new Promise((resolve,reject)=>{pending.set(++id,{resolve,reject});socket.send(JSON.stringify({id,method,params}));});
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;}
async function click(x,y){for(const type of ['mousePressed','mouseReleased'])await call('Input.dispatchMouseEvent',{type,x,y,button:'left',clickCount:1});await sleep(200);}
const chrome=()=>evaluate(`JSON.parse(pd.command('chrome'))`);
try{
 await call('Network.enable');await call('Network.setCacheDisabled',{cacheDisabled:true});
 const startUrl=new URL(page.url);startUrl.searchParams.delete('help');startUrl.searchParams.delete('catalog');startUrl.searchParams.delete('play');startUrl.searchParams.set('example','G02.delay.loop.pd');
 await call('Page.navigate',{url:startUrl.href});
 for(let i=0;i<120;i++){if(await evaluate(`!!globalThis.pd&&!document.getElementById('boot')&&new URL(location.href).searchParams.has('example')`))break;await sleep(500);}
 await evaluate(`pd.command('chrome',JSON.stringify({menu_visible:true,sidebar_visible:true}));pd.stop();true`);
 await sleep(300);
 await click(600,250); // Give the Pd canvas focus before replacing it with Help.
 await evaluate(`pd.command('help',JSON.stringify({action:'catalog'}));true`);
 await sleep(300);
 assert(await evaluate(`new URL(location.href).searchParams.has('catalog')&&!new URL(location.href).searchParams.has('example')`),'Help catalog must use ?catalog');
 await click(164,56); // Sidebar header button.
 assert.equal((await chrome()).sidebar_visible,false);
 for(const expected of [true,false,true]){
  await click(194,12); // Window menu.
  await click(210,154); // Sidebar menu item.
  assert.equal((await chrome()).sidebar_visible,expected,'Window > Sidebar must toggle in Help');
 }
 await click(350,60); // Focus the Help search input, then exercise the menu again.
 await click(194,12);await click(210,154);assert.equal((await chrome()).sidebar_visible,false);
 await click(194,12);await click(210,154);assert.equal((await chrome()).sidebar_visible,true);
 await call('Page.reload',{ignoreCache:true});
 for(let i=0;i<120;i++){
  if(await evaluate(`!!globalThis.pd&&!document.getElementById('boot')&&JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).catalog`))break;
  await sleep(500);
 }
 assert(await evaluate(`JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).catalog`),'Reloading ?catalog must open the catalog');
 assert(await evaluate(`new URL(location.href).searchParams.has('catalog')`));
 console.log('PASS: hide Sidebar in Help, restore through Window menu, repeated toggles and search focus');
 console.log('PASS: Help URL and direct ?catalog reload');
}finally{await call('Network.setCacheDisabled',{cacheDisabled:false}).catch(()=>{});socket.close();}

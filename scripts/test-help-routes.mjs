import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
const profile=(await readFile('target/wasm-cold-browser-profile.txt','utf8')).trim();
const port=(await readFile(`${profile}/DevToolsActivePort`,'utf8')).split('\n')[0];
const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page=pages.find(p=>p.url.startsWith('http://127.0.0.1:57654/'));assert(page);
const socket=new WebSocket(page.webSocketDebuggerUrl);await new Promise(r=>socket.onopen=r);
let id=0;const pending=new Map();socket.onmessage=e=>{const m=JSON.parse(e.data),p=pending.get(m.id);if(p){pending.delete(m.id);m.error?p.reject(m.error):p.resolve(m.result);}};
const call=(method,params={})=>new Promise((resolve,reject)=>{pending.set(++id,{resolve,reject});socket.send(JSON.stringify({id,method,params}));});
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;}
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function wait(expression){for(let i=0;i<160;i++){if(await evaluate(expression))return;await sleep(250);}throw Error('Timeout: '+expression);}
try{
 await call('Network.enable');await call('Network.setCacheDisabled',{cacheDisabled:true});
 for(const [id,title] of [['pd-help-osc~-help.pd','osc~-help.pd'],['else-help-sine~-help.pd','sine~-help.pd'],['cyclone-help-cycle~-help.pd','cycle~-help.pd']]){
  await call('Page.navigate',{url:'http://127.0.0.1:57654/?help='+encodeURIComponent(id)});
  await wait(`!!globalThis.pd&&!document.getElementById('boot')&&pd.command('title')===${JSON.stringify(title)}`);
  await wait(`pdHost.levels()[0]===1&&Array.from(pdHost.levels()).slice(2,6).some(v=>v>-80)`);
  console.log('PASS: live AudioWorklet help audio and meters',id,await evaluate('Array.from(pdHost.levels())'));
  await evaluate('pd.stop();true');
 }
 for(const name of ['osc~-help.pd','pd-help-osc~-help.pd','osc~']){
  await call('Page.navigate',{url:'http://127.0.0.1:57654/?help='+encodeURIComponent(name)});
  await wait(`!!globalThis.pd&&!document.getElementById('boot')&&pd.command('title')==='osc~-help.pd'`);
  const url=new URL(await evaluate('location.href'));
  assert.equal(url.searchParams.get('help'),'pd-help-osc~-help.pd');assert(!url.searchParams.has('example'));
  await evaluate('pd.stop();true');
 }
 await evaluate(`pd.command('help',JSON.stringify({action:'filter',query:'osc',library:'Vanilla'}));pd.command('help',JSON.stringify({action:'duration',seconds:1}));pd.command('help',JSON.stringify({action:'play'}));pd.command('help',JSON.stringify({action:'pause'}));true`);
 await wait(`new URL(location.href).searchParams.has('paused')`);
 const url=new URL(await evaluate('location.href'));
 assert(url.searchParams.has('catalog'));assert(url.searchParams.has('play'));assert.equal(url.searchParams.get('duration'),'1');assert.equal(url.searchParams.get('q'),'osc');assert.equal(url.searchParams.get('library'),'Vanilla');
 await call('Page.reload',{ignoreCache:true});
 await wait(`!!globalThis.pd&&!document.getElementById('boot')&&JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).active`);
 await wait(`!JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).loading`);
 const state=await evaluate(`JSON.parse(pd.command('help',JSON.stringify({action:'state'})))`);
 assert.equal(state.duration,1);assert.equal(state.playing,false);assert.equal(state.current.id,url.searchParams.get('help'));assert(state.results.length>0&&state.results.length<146);
 await evaluate(`pd.command('help',JSON.stringify({action:'play'}));true`);
 await wait(`JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).index>0||JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).completed`);
 console.log('PASS: help ID, filename and object-name links; filtered playlist URL, 1s duration, pause/reload and timed advance');
 await evaluate(`pd.command('help',JSON.stringify({action:'back'}));pd.stop();true`);
 await call('Page.navigate',{url:'http://127.0.0.1:57654/?catalog&library=Examples'});
 await wait(`!!globalThis.pd&&!document.getElementById('boot')&&JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).catalog`);
 const examples=await evaluate(`JSON.parse(pd.command('help',JSON.stringify({action:'state'})))`);
 assert.equal(examples.results.length,17);assert.equal(examples.duration,5);
 await evaluate(`pd.command('help',JSON.stringify({action:'duration',seconds:1}));pd.command('help',JSON.stringify({action:'play'}));true`);
 await wait(`JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).index>0`);
 await evaluate(`pd.command('help',JSON.stringify({action:'pause'}));true`);
 const exampleUrl=new URL(await evaluate('location.href'));
 assert(exampleUrl.searchParams.has('example'));assert(!exampleUrl.searchParams.has('help'));assert.equal(exampleUrl.searchParams.get('library'),'Examples');assert.equal(exampleUrl.searchParams.get('duration'),'1');
 await call('Page.reload',{ignoreCache:true});
 await wait(`!!globalThis.pd&&!document.getElementById('boot')&&JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).active`);
 await wait(`!JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).loading`);
 const restored=await evaluate(`JSON.parse(pd.command('help',JSON.stringify({action:'state'})))`);
 assert.equal(restored.queue.length,17);assert.equal(restored.playing,false);assert.equal(restored.duration,1);
 await evaluate(`pd.command('help',JSON.stringify({action:'back'}));pd.stop();true`);
 console.log('PASS: 17 Examples catalog entries, 5s default, timed playlist advancement and example URL reload');
 await call('Page.navigate',{url:'http://127.0.0.1:57654/?catalog&library=Tests'});
 await wait(`!!globalThis.pd&&!document.getElementById('boot')&&JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).catalog`);
 const fixtures=await evaluate(`JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).results.map(i=>i.id).sort()`);
 assert.deepEqual(fixtures,['editor-demo','test-gop-arrays','test-javascript-creation'].sort());
 for(const id of ['editor-demo','test-gop-arrays']){
  await evaluate(`import('./web/editor-host.js').then(h=>h.openEditorExample(${JSON.stringify(id)}))`);
  await wait(`JSON.parse(pd.command('controls')).length>0`);
  await evaluate('pd.stop();true');
 }
 console.log('PASS: Tests filter retains Editor demo, GOP/arrays and JavaScript fixtures with live controls');
 await call('Page.navigate',{url:'http://127.0.0.1:57654/?catalog&play&duration=2&sound=on_load&platform=native'});
 await wait(`!!globalThis.pd&&!document.getElementById('boot')&&JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).active`);
 let maxLevel=-100,advanced=false;
 for(let i=0;i<48;i++){
  const sample=await evaluate(`({index:JSON.parse(pd.command('help',JSON.stringify({action:'state'}))).index,levels:Array.from(pdHost.levels())})`);
  maxLevel=Math.max(maxLevel,...sample.levels.slice(2,6));advanced ||=sample.index>0;
  if(advanced&&maxLevel>-80)break;await sleep(250);
 }
 assert(advanced,'Filtered help queue must advance');assert(maxLevel>-80,'Filtered help queue must produce audible-level signal');
 console.log('PASS: advancing all-library on-load help queue produces live audio',maxLevel);
 await evaluate(`pd.command('help',JSON.stringify({action:'back'}));pd.stop();true`);
}finally{await call('Network.setCacheDisabled',{cacheDisabled:false}).catch(()=>{});socket.close();}

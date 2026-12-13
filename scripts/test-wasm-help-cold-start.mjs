// Exercise the built app, its real IndexedDB cache and AudioWorklet in Chrome.
import assert from 'node:assert/strict';
import {readFile,mkdir,writeFile} from 'node:fs/promises';
import {resolve} from 'node:path';
const profile=(await readFile('target/wasm-cold-browser-profile.txt','utf8')).trim();
const port=(await readFile(resolve(profile,'DevToolsActivePort'),'utf8')).split('\n')[0];
const origin=process.argv[2]??'http://127.0.0.1:57654';
const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page=pages.find(p=>p.url==='about:blank');assert(page,'Use a fresh blank browser profile');
const socket=new WebSocket(page.webSocketDebuggerUrl);await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=reject;});
let sequence=0;const pending=new Map(),responses=[],failures=[],exceptions=[];
socket.onmessage=event=>{const r=JSON.parse(event.data),p=pending.get(r.id);if(p){clearTimeout(p.timer);pending.delete(r.id);r.error?p.reject(Error(JSON.stringify(r.error))):p.resolve(r.result);}else if(r.method==='Network.responseReceived'&&r.params.response.url.includes('/pd-help/')){const v=r.params.response;responses.push({url:v.url,status:v.status,diskCache:!!v.fromDiskCache,serviceWorker:!!v.fromServiceWorker});}else if(r.method==='Network.loadingFailed')failures.push(r.params);else if(r.method==='Runtime.exceptionThrown')exceptions.push(r.params.exceptionDetails);};
const call=(method,params={})=>new Promise((resolve,reject)=>{const id=++sequence,timer=setTimeout(()=>{pending.delete(id);reject(Error('Timeout: '+method));},120000);pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({id,method,params}));});
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true,userGesture:true});if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value;}
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
async function ready(){for(let i=0;i<90;i++){const state=await evaluate(`({ready:!!globalThis.pd&&!!document.querySelector('canvas')&&!document.getElementById('boot'),boot:document.getElementById('boot')?.textContent})`);if(/failed|could not start/i.test(state.boot??''))throw Error(state.boot);if(state.ready)return;await delay(1000);}throw Error('WASM app did not boot');}
async function open(id){return evaluate(`(async()=>{const host=await import('./web/editor-host.js');await host.openEditorExample(${JSON.stringify(id)});return {url:location.href,sourceLength:pd.source().length,nodes:pd.snapshot().nodes?.length??null};})()`);}
async function cacheEntries(){return evaluate(`new Promise((resolve,reject)=>{const request=indexedDB.open('gpui-pd-help',1);request.onerror=()=>reject(request.error);request.onsuccess=()=>{const db=request.result,tx=db.transaction('packs'),store=tx.objectStore('packs'),keys=store.getAllKeys(),values=store.getAll();tx.oncomplete=()=>{const result=keys.result.map((key,i)=>({sha256:key,bytes:values.result[i].byteLength}));db.close();resolve(result);};};})`);}
const report={origin,profile,started:new Date().toISOString(),scope:'Actual built WASM editor, AudioWorklet and production IndexedDB; fresh profile and HTTP cache disabled. PCM meters do not establish acoustic speaker output.'};
try{
 await call('Page.enable');await call('Network.enable');await call('Runtime.enable');await call('Network.setCacheDisabled',{cacheDisabled:true});
 await call('Page.addScriptToEvaluateOnNewDocument',{source:`globalThis.__downloadEvents=[];addEventListener('pd-download',event=>{if(__downloadEvents.length<3000)__downloadEvents.push(event.detail);});`});
 report.initialStorage=await call('Storage.getUsageAndQuota',{origin:new URL(origin).origin});assert.equal(report.initialStorage.usage,0);
 if(process.argv.includes('--throttle'))await call('Network.emulateNetworkConditions',{offline:false,latency:40,downloadThroughput:2097152,uploadThroughput:2097152});
 const navigationStarted=Date.now();await call('Page.navigate',{url:origin+'/'});
 if(process.argv.includes('--throttle')){await delay(1500);const shot=await call('Page.captureScreenshot',{format:'png'});await mkdir('target/released-help-tests',{recursive:true});await writeFile('target/released-help-tests/wasm-download-progress.png',Buffer.from(shot.data,'base64'));report.progressBar=await evaluate(`({visible:!document.getElementById('download-status').hidden,label:document.getElementById('download-label').textContent,value:document.getElementById('download-progress').value})`);assert(report.progressBar.visible);}
 await ready();report.editorReadyMs=Date.now()-navigationStarted;
 for(let i=0;i<60;i++){if(await evaluate(`new URL(location.href).searchParams.has('example')`))break;await delay(500);}
 const core=await evaluate(`fetch('./library/manifest.json').then(r=>r.json())`);
 report.startupExample=await evaluate(`new URL(location.href).searchParams.get('example')`);
 assert(core.examples.some(e=>e.path.split('/').at(-1)===report.startupExample),'Bare URL must open one of the 17 bundled examples');
 report.startupHelpZipRequests=responses.filter(r=>r.url.endsWith('.zip'));assert.equal(report.startupHelpZipRequests.length,0,'Startup must not download help ZIPs');
 report.downloadEvents=await evaluate('globalThis.__downloadEvents');assert(report.downloadEvents.some(e=>e.label==='Downloading editor'&&e.loaded>0&&e.total>0),'Editor byte progress must be reported');
 report.startupResources=await evaluate(`performance.getEntriesByType('resource').filter(r=>/gpui_pd_bg.wasm|catalog.json|help-source.json/.test(r.name)).map(r=>({url:r.name,startMs:r.startTime,durationMs:r.duration,encodedBytes:r.encodedBodySize,decodedBytes:r.decodedBodySize}))`);
 report.opened=[];
 for(const id of ['pd-help-osc~-help.pd','else-help-above-help.pd','cyclone-help-accum-help.pd']){const state=await open(id);assert(state.sourceLength>0);report.opened.push({id,...state});console.log('Opened',id);}
 report.coldRequests=responses.slice();assert.equal(report.coldRequests.length,4);assert(report.coldRequests.every(r=>r.status===200&&!r.diskCache&&!r.serviceWorker));
 report.cache=await cacheEntries();assert.equal(report.cache.length,4);
 const pin=JSON.parse(await readFile('help-release.json','utf8'));for(const record of [pin.catalog,...Object.values(pin.packs)])assert(report.cache.some(x=>x.sha256===record.sha256&&x.bytes===record.bytes));
 await open('pd-help-osc~-help.pd');await evaluate(`pd.start();true`);await delay(1500);
 report.levels=await evaluate('Array.from(pdHost.levels())');
 assert.equal(report.levels[0],1,'AudioWorklet must be running');assert(report.levels.slice(2,6).some(v=>v>-90),'Oscillator must produce signal');
 const before=responses.length;await call('Page.reload',{ignoreCache:true});await ready();await open('pd-help-osc~-help.pd');
 assert.equal(responses.length,before,'Reload must use persistent IndexedDB for help');
 await call('Network.emulateNetworkConditions',{offline:true,latency:0,downloadThroughput:0,uploadThroughput:0});
 report.offline=[];for(const id of ['else-help-above-help.pd','cyclone-help-accum-help.pd','pd-help-osc~-help.pd'])report.offline.push({id,...await open(id)});
 assert.equal(responses.length,before,'Offline library switching must use cached ZIPs');
 await call('Network.emulateNetworkConditions',{offline:false,latency:0,downloadThroughput:-1,uploadThroughput:-1});
 await evaluate('pd.start();true');
 report.persistentCache=await cacheEntries();report.networkFailures=failures;report.exceptions=exceptions;assert.equal(exceptions.length,0);
 const shot=await call('Page.captureScreenshot',{format:'png'});await mkdir('target/released-help-tests',{recursive:true});await writeFile('target/released-help-tests/wasm-cold-start.png',Buffer.from(shot.data,'base64'));
 report.status='pass';
 await evaluate('pd.stop();true');
}catch(error){report.status='fail';report.error=String(error);report.networkFailures=failures;report.exceptions=exceptions;process.exitCode=1;}
finally{await call('Network.emulateNetworkConditions',{offline:false,latency:0,downloadThroughput:-1,uploadThroughput:-1}).catch(()=>{});socket.close();await mkdir('target/released-help-tests',{recursive:true});await writeFile('target/released-help-tests/wasm-cold-start.json',JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report,null,2));}

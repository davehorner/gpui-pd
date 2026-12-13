// Run the production ZIP loader inside a connected browser/WebView, without staging help.
import {readFile,mkdir,writeFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
const port=process.argv[2]??'9229';
const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page=pages.find(p=>p.type==='page')??pages[0];
if(!page)throw Error('No debug page');
const socket=new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=reject;});
let sequence=0;const pending=new Map();
socket.onmessage=event=>{const r=JSON.parse(event.data),p=pending.get(r.id);if(r.method==='Network.loadingFailed')console.error('Network failure:',JSON.stringify(r.params));if(p){pending.delete(r.id);r.error?p.reject(r.error):p.resolve(r.result);}};
const call=(method,params)=>new Promise((resolve,reject)=>{const id=++sequence;pending.set(id,{resolve,reject});socket.send(JSON.stringify({id,method,params}));});
if(process.argv.includes('--progress')){
 try{console.log(JSON.stringify(await call('Runtime.evaluate',{expression:'globalThis.__helpZipAuditProgress',returnByValue:true})));}finally{socket.close();}
 process.exit(0);
}
const source=await readFile(new URL('../web/help-library.js',import.meta.url),'utf8');
const statusSource=await readFile(new URL('../web/download-status.js',import.meta.url),'utf8');
const release=JSON.parse(await readFile(new URL('../help-release.json',import.meta.url),'utf8'));
const audio=process.argv.includes('--audio');
const engineOption=process.argv.find(a=>a.startsWith('--engine-dir='));
const engineDir=engineOption?resolve(engineOption.slice('--engine-dir='.length)):new URL('../web/engine/',import.meta.url);
const engineFile=name=>engineOption?resolve(engineDir,name):new URL(name,engineDir);
const only=process.argv.filter(a=>a.startsWith('--only=')).map(a=>a.slice(7));
const audit=audio?{
 source:await readFile(engineFile('pd-engine.js'),'utf8'),
 binary:(await readFile(engineFile('pd-engine.wasm'))).toString('base64'),
 worker:await readFile(new URL('./help-wasm-audit-worker.js',import.meta.url),'utf8'),
}:null;
if(audit)audit.sha256=createHash('sha256').update(Buffer.from(audit.binary,'base64')).digest('hex');
try{
 await call('Network.enable',{});
 const expression=`(async()=>{
 const statusUrl=URL.createObjectURL(new Blob([${JSON.stringify(statusSource)}],{type:'text/javascript'}));
 const source=${JSON.stringify(source)}.replace("'./download-status.js'",JSON.stringify(statusUrl));
 const url=URL.createObjectURL(new Blob([source],{type:'text/javascript'}));
 try{
 const {createHelpLibrary}=await import(url),requests=[],memory=new Map();
 const cache=async(k,v)=>{if(v)memory.set(k,v);return memory.get(k)??null;};
 const fetcher=async(url)=>{requests.push(url);return fetch(url);};
 const help=await createHelpLibrary({release:${JSON.stringify(release)},cache,fetcher});
 if(help.examples.length!==982||requests.length!==1||help.files.length)throw Error('Catalog-first failed');
 const libraries=[];
 for(const library of ['vanilla','else','cyclone']){
 const example=help.examples.find(e=>e.library===library);await help.ensure(example);
 if(!help.files.some(f=>f.path==='/pd/'+example.path))throw Error('Missing mounted help '+example.id);
 libraries.push({library,example:example.id,files:help.files.length});
 }
 const offline=await createHelpLibrary({release:${JSON.stringify(release)},cache,fetcher:()=>{throw Error('Unexpected offline fetch');}});
 for(const library of ['vanilla','else','cyclone'])await offline.ensure(offline.examples.find(e=>e.library===library));
 const result={version:${JSON.stringify(release.version)},userAgent:navigator.userAgent,catalog:help.examples.length,requests,libraries,files:help.files.length,offlineFiles:offline.files.length,loader_status:'pass',scope:'Live HTTPS catalog and all three released ZIPs; SHA-256 and companion verification, memory mounting, offline memory-cache reuse. Not acoustic or GUI interaction testing.'};
 const audit=${JSON.stringify(audit)};
 if(audit){
 const binary=Uint8Array.from(atob(audit.binary),c=>c.charCodeAt(0)),workerUrl=URL.createObjectURL(new Blob([audit.worker],{type:'text/javascript'}));
 let worker;
 const exchange=(data,timeout=15000)=>new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(Error('Worker timeout')),timeout);worker.onmessage=({data})=>{clearTimeout(timer);resolve(data);};worker.onerror=e=>{clearTimeout(timer);reject(Error(e.message));};worker.postMessage(data);});
 const start=async()=>{worker=new Worker(workerUrl,{type:'module'});const r=await exchange({kind:'init',source:audit.source,binary,files:help.files});if(r.kind!=='ready')throw Error(JSON.stringify(r));};
 const reports=[];
 try{await start();for(const example of help.examples.filter(e=>!${JSON.stringify(only)}.length||${JSON.stringify(only)}.includes(e.id))){
 let report;try{report=await exchange({kind:'patch',example},5000);}catch(error){report={id:example.id,library:example.library,status:'fail',completed:false,error:String(error),sound_behavior:'unknown'};}
 reports.push(report);globalThis.__helpZipAuditProgress={completed:reports.length,total:help.examples.length,last:example.id};
 if(!report.completed){worker.terminate();await start();}
 }result.audioReports=reports;result.audio_status=reports.every(r=>r.status==='pass')?'pass':'fail';result.engine='gpui-pd vanilla WASM engine; no ext-else/ext-cyclone DSP classes';result.engine_sha256=audit.sha256;result.audioScope='One second offline stereo PCM per original patch, DSP on, audition gain 0.55, no control interactions.';
 }finally{worker?.terminate();URL.revokeObjectURL(workerUrl);}
 }
 return result;
 }finally{URL.revokeObjectURL(url);URL.revokeObjectURL(statusUrl);}})()`;
 const response=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true});
 if(response.exceptionDetails)throw Error(JSON.stringify(response.exceptionDetails));
 const result=response.result.value;
 await mkdir('target/released-help-tests',{recursive:true});
 await writeFile(`target/released-help-tests/webview-${port}${only.length?'-focused':''}${engineOption?'-custom-engine':''}.json`,JSON.stringify(result,null,2)+'\n');
 const {audioReports,...summary}=result;
 if(audioReports)summary.audioSummary={total:audioReports.length,pass:audioReports.filter(r=>r.status==='pass').length,fail:audioReports.filter(r=>r.status==='fail').length,on_load:audioReports.filter(r=>r.sound_behavior==='on_load').length,incomplete:audioReports.filter(r=>!r.completed).length};
 console.log(JSON.stringify(summary,null,2));
}finally{socket.close();}

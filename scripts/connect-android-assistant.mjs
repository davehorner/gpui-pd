// USB-only connector for an application-owned debug WebView. Credentials stay
// in the process environment and the running page, never in an app asset or URL.
import {readFile,writeFile} from 'node:fs/promises';
import {execFile} from 'node:child_process';
import {promisify,parseArgs} from 'node:util';
const {values}=parseArgs({options:{serial:{type:'string'},package:{type:'string'},'info-file':{type:'string'},id:{type:'string'},'state-file':{type:'string'},watch:{type:'boolean',default:false}}});
for(const key of ['serial','package','info-file'])if(!values[key])throw Error(`Missing --${key}`);
const token=process.env.GPUI_PD_MCP_BRIDGE_TOKEN;
if(!token||token.length<32)throw Error('Set GPUI_PD_MCP_BRIDGE_TOKEN to the desktop relay token');
const id=values.id??`android-${values.serial.replace(/[^A-Za-z0-9_-]/g,'_')}`;
const execute=promisify(execFile),sleep=ms=>new Promise(r=>setTimeout(r,ms));
const adb=async(...args)=>(await execute('adb',['-s',values.serial,...args],{timeout:20000})).stdout.trim();
let socket,forward,pid,sequence=0,connected=false,lastError="",phase="starting";
const pending=new Map();
async function close(){socket?.close();socket=null;if(forward){await adb('forward','--remove',`tcp:${forward}`).catch(()=>{});forward=null;}}
function call(method,params={}){return new Promise((resolve,reject)=>{const next=++sequence;const timer=setTimeout(()=>{pending.delete(next);reject(Error('Phone debugger timed out'));},10000);pending.set(next,{resolve,reject,timer});socket.send(JSON.stringify({id:next,method,params}));});}
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});if(r.exceptionDetails)throw Error('Phone page is not ready');return r.result.value;}
for(const signal of ['SIGINT','SIGTERM'])process.on(signal,()=>{close().finally(()=>process.exit());});
try{
 do{
  try{
   phase='reading desktop endpoint';const info=JSON.parse(await readFile(values['info-file'],'utf8'));const url=new URL(info.url);
   if(!['127.0.0.1','localhost','[::1]'].includes(url.hostname)||!['http:','https:'].includes(url.protocol))throw Error('Expected a local desktop relay');
   phase='forwarding USB relay';await adb('reverse',`tcp:${url.port}`,`tcp:${url.port}`);
   phase='locating Android app';const nextPid=(await adb('shell','pidof',values.package)).split(' ')[0];if(!nextPid)throw Error('Open the Android app');
   if(pid!==nextPid||!socket||socket.readyState!==1){
    await close();pid=nextPid;connected=false;
    phase='attaching phone debugger';forward=await adb('forward','tcp:0',`localabstract:webview_devtools_remote_${pid}`);
    if(values['state-file'])await writeFile(values['state-file'],JSON.stringify({serial:values.serial,forward,pid}));
    const pages=await(await fetch(`http://127.0.0.1:${forward}/json/list`)).json();
    const page=pages.find(p=>p.type==='page'&&p.url.startsWith('http://127.0.0.1:'));if(!page)throw Error('Local editor page not ready');
    socket=new WebSocket(page.webSocketDebuggerUrl);await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=reject;});
    socket.onmessage=e=>{const m=JSON.parse(e.data),p=pending.get(m.id);if(p){pending.delete(m.id);clearTimeout(p.timer);m.error?p.reject(Error('Phone debugger error')):p.resolve(m.result);}};
   }
   phase='waiting for editor';if(!await evaluate('typeof globalThis.pd?.command==="function"'))throw Error('Editor starting');
   const settings={url:url.href,token,id};
   phase='connecting assistant';
   const expression=`(async()=>{
     const old=globalThis.__gpuiPdAssistantConnector;
     if(!old||old.url!==${JSON.stringify(url.href)}||old.id!==${JSON.stringify(id)}){
       const host=await import('./web/editor-host.js');
       host.connectEditorMcp(${JSON.stringify(settings)});
       globalThis.__gpuiPdAssistantConnector={url:${JSON.stringify(url.href)},id:${JSON.stringify(id)}};
     }
     return JSON.parse(pd.command('assistant',JSON.stringify({action:'poll'}))).status;
   })()`;
   new Function(expression); // Validate generated JavaScript before sending it to the phone.
   const result=await evaluate(expression);
   if(result&&(!connected)){connected=true;console.log(`Phone assistant connected (${id})`);}
   if(connected&&!values.watch)break;
  }catch(error){const detail=`${phase}: ${error.message??'unavailable'}`;if(detail!==lastError){console.log(`Waiting: ${detail}`);lastError=detail;}if(connected)console.log('Waiting for phone or desktop reconnect');connected=false;if(!values.watch)throw Error('Could not connect; open the app and verify the desktop relay and USB authorization');}
  await sleep(1000);
 }while(true);
}finally{await close();}

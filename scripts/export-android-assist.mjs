// Read a stopped assist from this application's debug WebView in bounded chunks.
import {execFile} from 'node:child_process';
import {promisify,parseArgs} from 'node:util';
import {writeFile} from 'node:fs/promises';
const {values}=parseArgs({options:{serial:{type:'string'},package:{type:'string'},output:{type:'string'}}});
for(const key of ['serial','package','output'])if(!values[key])throw Error(`Missing --${key}`);
if(!/^[A-Za-z][A-Za-z0-9_.]+$/.test(values.package))throw Error('Invalid app package');
const execute=promisify(execFile),adb=async(...a)=>(await execute('adb',['-s',values.serial,...a],{timeout:20000})).stdout.trim();
const pid=(await adb('shell','pidof',values.package)).split(' ')[0];if(!/^\d+$/.test(pid))throw Error('Application is not running');
const forward=await adb('forward','tcp:0',`localabstract:webview_devtools_remote_${pid}`);
let socket,sequence=0;const pending=new Map();
try{
 const pages=await(await fetch(`http://127.0.0.1:${forward}/json/list`)).json();
 const page=pages.find(p=>p.type==='page'&&p.url.startsWith('http://127.0.0.1:'));if(!page)throw Error('Application editor page unavailable');
 socket=new WebSocket(page.webSocketDebuggerUrl);await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=reject;});
 socket.onmessage=e=>{const m=JSON.parse(e.data),p=pending.get(m.id);if(p){pending.delete(m.id);clearTimeout(p.timer);m.error?p.reject(Error('Application debugger failed')):p.resolve(m.result);}};
 async function evaluate(expression){const r=await new Promise((resolve,reject)=>{const id=++sequence,timer=setTimeout(()=>{pending.delete(id);reject(Error('Application export timed out'));},15000);pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({id,method:'Runtime.evaluate',params:{expression,returnByValue:true,awaitPromise:true}}));});if(r.exceptionDetails)throw Error('Application export failed');return r.result.value;}
 if(await evaluate("JSON.parse(pd.command('assist','')).recording"))throw Error('Stop the recording before exporting');
 const length=await evaluate("globalThis.__gpuiPdAssistExport = pd.command('assist',JSON.stringify({action:'export'})); globalThis.__gpuiPdAssistExport.length");
 if(!Number.isSafeInteger(length)||length>64*1024*1024)throw Error('Invalid assist size');
 const chunks=[];for(let i=0;i<length;i+=131072)chunks.push(await evaluate(`globalThis.__gpuiPdAssistExport.slice(${i},${i+131072})`));
 const text=chunks.join(''),data=JSON.parse(text);if(data.format!=='gpui-pd-assist')throw Error('Invalid assist format');
 await writeFile(values.output,text,{encoding:'utf8',flag:'wx'});await evaluate('delete globalThis.__gpuiPdAssistExport');
 console.log(`Exported ${data.events.length} events (${length} characters)`);
}finally{socket?.close();await adb('forward','--remove',`tcp:${forward}`).catch(()=>{});}

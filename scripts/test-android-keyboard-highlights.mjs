import {writeFile} from 'node:fs/promises';
const port=process.argv[2];
const pages=await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
if(!pages.length)throw new Error('No debug WebView page found');
const page=pages.find(p=>p.url.startsWith('http://127.0.0.1:'))??pages[0];
const socket=new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=reject;});
let sequence=0;const pending=new Map();
socket.onmessage=event=>{const result=JSON.parse(event.data);if(result.id&&pending.has(result.id)){const {resolve,reject,timer}=pending.get(result.id);clearTimeout(timer);pending.delete(result.id);result.error?reject(result.error):resolve(result.result);}};
function call(method,params={}){return new Promise((resolve,reject)=>{const id=++sequence,timer=setTimeout(()=>{pending.delete(id);reject(new Error(`Timeout: ${method}`));},20000);pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({id,method,params}));});}
const evaluate=async expression=>{const result=await call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});if(result.exceptionDetails)throw new Error(JSON.stringify(result.exceptionDetails));return result.result.value;};
try{
 await evaluate(`pd.start();new Promise(r=>setTimeout(r,250))`);
 await evaluate(`(()=>{const t=JSON.parse(patchApp.command('controls')).find(c=>!c.path.length&&c.text.startsWith('tgl '));patchApp.command('interact',JSON.stringify({id:t.id,action:'value',value:1}));})()`);
 const result=await evaluate(`(async()=>{const frames=[];for(let i=0;i<40;i++){const c=JSON.parse(patchApp.command('controls'));frames.push(c.filter(n=>n.text.includes('keyboard')).map(n=>n.active_notes));await new Promise(r=>setTimeout(r,100));}return frames;})()`);
 const chords=result.flat().filter(n=>n?.length);
 if(!chords.length)throw new Error('No highlighted keys received');
 console.log(JSON.stringify({pass:true,maxNotes:Math.max(...chords.map(n=>n.length)),distinctChords:new Set(chords.map(n=>JSON.stringify(n))).size}));
}finally{socket.close();}
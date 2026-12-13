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
 const point=await evaluate(`(()=>{if(document.getElementById('enable-audio'))throw new Error('Enable sound still exists');patchAppSuspend();const t=JSON.parse(patchApp.command('controls')).find(c=>!c.path.length&&c.text.startsWith('tgl '));patchApp.command('interact',JSON.stringify({id:t.id,action:'value',value:0}));const v=JSON.parse(patchApp.command('canvas-view')),r=document.querySelector('canvas').getBoundingClientRect();return {x:r.left+v.origin[0]+v.offset[0]+234*v.zoom,y:r.top+v.origin[1]+v.offset[1]+43*v.zoom};})()`);
 await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{id:1,...point}]});
 await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
 const result=await evaluate(`(async()=>{let peak=-100;for(let n=0;n<20;n++){await new Promise(r=>setTimeout(r,80));const l=pdHost.levels();peak=Math.max(peak,l[4],l[5]);}return {peak,running:pdHost.levels()[0],value:JSON.parse(patchApp.command('controls')).find(c=>!c.path.length&&c.text.startsWith('tgl ')).value};})()`);
 if(result.peak<=-80||!result.running||result.value!==1)throw new Error(JSON.stringify(result));
 console.log(JSON.stringify({pass:true,...result}));
}finally{socket.close();}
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
 const before=await evaluate(`(()=>{const p=JSON.parse(patchApp.command('current')),b=p.nodes.find(n=>n.text.startsWith('bng ')&&n.text.includes('automation')),v=JSON.parse(patchApp.command('canvas-view')),r=document.querySelector('canvas').getBoundingClientRect();return {x:r.left+v.origin[0]+v.offset[0]+(b.x+9)*v.zoom,y:r.top+v.origin[1]+v.offset[1]+(b.y+9)*v.zoom,list:p.nodes.find(n=>n.text.startsWith('list store ')&&n.text.includes(' - ')).text};})()`);
 await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{id:1,x:before.x,y:before.y}]});
 await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
 await evaluate(`new Promise(r=>setTimeout(r,700))`);
 const after=await evaluate(`JSON.parse(patchApp.command('current')).nodes.find(n=>n.text.startsWith('list store ')&&n.text.includes(' - ')).text`);
 if(after===before.list)throw new Error('Touch trigger did not change chords');
 console.log(JSON.stringify({pass:true,before:before.list,after}));
}finally{socket.close();}
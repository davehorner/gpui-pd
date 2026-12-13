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
try {
  await evaluate(`patchApp.command('canvas-view','reset')`);
  await evaluate(`new Promise(r=>setTimeout(r,120))`);
  const initial=await evaluate(`({view:JSON.parse(patchApp.command('canvas-view')),source:patchApp.command('source')})`);
  const rect=await evaluate(`(()=>{const r=document.querySelector('canvas').getBoundingClientRect();return {x:r.left,y:r.top};})()`);
  const x=initial.view.origin[0]+rect.x+100,y=initial.view.origin[1]+rect.y+100;
  const points=[{id:1,x,y},{id:2,x:x+60,y}];
  await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[points[0]]});
  await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:points});
  await call('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:points.map(p=>({...p,x:p.x-50,y:p.y-25}))});
  await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[{...points[1],x:points[1].x-50,y:y-25}]});
  await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
  await evaluate(`new Promise(r=>setTimeout(r,150))`);
  const after=await evaluate(`({view:JSON.parse(patchApp.command('canvas-view')),source:patchApp.command('source')})`);
  console.log(JSON.stringify({before:initial.view,after:after.view,source_unchanged:initial.source===after.source}));
  if(initial.source!==after.source)throw new Error('Pan edited the patch');
  if(Math.abs(after.view.zoom-initial.view.zoom)>0.01||after.view.offset.some((v,i)=>Math.abs(v-initial.view.offset[i])>1))throw new Error('Two-finger translation moved the view');
} finally {socket.close();}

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
  const enable=await evaluate(`(()=>{const b=document.getElementById('enable-audio');if(!b||b.hidden)return null;const r=b.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2};})()`);
  if(enable){await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[enable]});await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});await evaluate(`new Promise(r=>setTimeout(r,700))`);}
  await evaluate(`patchApp.command('canvas-view','reset');patchApp.command('canvas-view','home')`);
  await evaluate(`new Promise(r=>setTimeout(r,150))`);
  const toggle=await evaluate(`(()=>{const v=JSON.parse(patchApp.command('canvas-view')),r=document.querySelector('canvas').getBoundingClientRect(),c=JSON.parse(patchApp.command('controls')).find(c=>!c.path.length&&c.text.startsWith('tgl ')),x=v.origin[0]+234*v.zoom+v.offset[0],y=v.origin[1]+43*v.zoom+v.offset[1];return {x:x+r.left,y:y+r.top,id:c.id,before:c.value,hit:patchApp.wasm.editor_control_hit(x,y)};})()`);
  const tap=async()=>{await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{id:1,x:toggle.x,y:toggle.y}]});await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});await evaluate(`new Promise(r=>setTimeout(r,120))`);};
  await tap();
  const after=await evaluate(`JSON.parse(patchApp.command('controls')).find(c=>c.id===${toggle.id}).value`);
  const peak=await evaluate(`(async()=>{let peak=-100;for(let n=0;n<8;n++){await new Promise(r=>setTimeout(r,80));const l=pdHost.levels();peak=Math.max(peak,l[4],l[5]);}return peak;})()`);
  console.log(JSON.stringify({toggle,after}));
  await tap();
  const restored=await evaluate(`JSON.parse(patchApp.command('controls')).find(c=>c.id===${toggle.id}).value`);
  if(after===toggle.before||restored!==toggle.before)throw new Error('Touch toggle did not respond and restore');
  if(after===1&&peak<=-80)throw new Error('Start toggle changed visually but did not make audio');
  const view=await evaluate(`JSON.parse(patchApp.command('canvas-view'))`);
  const x=view.origin[0]+150,y=view.origin[1]+150;
  await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{id:1,x,y},{id:2,x:x+60,y}]});
  await call('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{id:1,x:x-30,y},{id:2,x:x+90,y}]});
  await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
  await evaluate(`new Promise(r=>setTimeout(r,150))`);
  const zoomed=await evaluate(`JSON.parse(patchApp.command('canvas-view'))`);
  console.log(JSON.stringify({before:view,zoomed}));
  if(Math.abs(zoomed.zoom-2)>0.05)throw new Error('Pinch did not double zoom');
  await evaluate(`patchApp.command('canvas-view','reset');patchApp.command('canvas-view','home')`);
} finally {socket.close();}

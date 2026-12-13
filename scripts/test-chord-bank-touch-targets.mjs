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
  const results=[];
  for(const zoom of [0.5,1,2]){
    await evaluate(`patchApp.command('canvas-view','reset');patchApp.command('canvas-gesture',JSON.stringify({delta:[0,0],scale:${zoom},anchor:[0,0]}));patchApp.command('canvas-view','home')`);
    await evaluate(`new Promise(r=>setTimeout(r,150))`);
    const state=await evaluate(`(()=>{const v=JSON.parse(patchApp.command('canvas-view')),r=document.querySelector('canvas').getBoundingClientRect(),c=JSON.parse(patchApp.command('controls')).find(c=>!c.path.length&&c.text.startsWith('tgl ')),n=JSON.parse(patchApp.command('current')).nodes[c.index],size=Number(n.text.split(/\\s+/)[1]);return {x:v.origin[0]+r.left+v.offset[0]+n.x*v.zoom,y:v.origin[1]+r.top+v.offset[1]+n.y*v.zoom,w:size*v.zoom,h:size*v.zoom,id:c.id,value:c.value,rect:{x:r.left,y:r.top}};})()`);
    let expected=state.value;
    const points=[[.5,.5,true],[state.w-.5,.5,true],[state.w-.5,state.h-.5,true],[.5,state.h-.5,true],[state.w/2,state.h/2,true],[-1.5,state.h/2,false],[state.w+1.5,state.h/2,false],[state.w/2,-1.5,false],[state.w/2,state.h+1.5,false]];
    for(const [dx,dy,inside]of points){
      // Exercise first activation, rather than only an already selected widget.
      await evaluate(`patchApp.command('select','[]')`);
      const x=state.x+dx,y=state.y+dy;
      const hit=await evaluate(`patchApp.wasm.editor_control_hit(${x-state.rect.x},${y-state.rect.y})`);
      if(hit!==inside)throw new Error(JSON.stringify({zoom,dx,dy,inside,hit,state}));
      await call('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{id:1,x,y}]});
      if(inside)await call('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{id:1,x:x+1,y:y+1}]});
      await call('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
      await evaluate(`new Promise(r=>setTimeout(r,40))`);
      const value=await evaluate(`JSON.parse(patchApp.command('controls')).find(c=>c.id===${state.id}).value`);
      if(inside)expected=expected?0:1;
      if(value!==expected)throw new Error(JSON.stringify({zoom,dx,dy,inside,expected,value}));
    }
    await evaluate(`patchApp.command('interact',JSON.stringify({id:${state.id},action:'value',value:${state.value}}))`);
    results.push({zoom,width:state.w,height:state.h,inside:5,outside:4});
  }
  await evaluate(`patchApp.command('canvas-view','reset');patchApp.command('canvas-view','home')`);
  console.log(JSON.stringify({pass:true,results}));
} finally {socket.close();}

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
  await call('Page.enable');
  await call('Page.addScriptToEvaluateOnNewDocument',{source:`
    globalThis.bootFrames=[];
    function sample(){
      const canvas=document.querySelector('canvas'),ready=document.body?.classList.contains('ready');
      let view;try{view=globalThis.patchApp&&JSON.parse(patchApp.command('canvas-view'));}catch{}
      bootFrames.push({ready:!!ready,canvas:!!canvas,opacity:canvas?getComputedStyle(canvas).opacity:null,view});
      if(ready){globalThis.bootComplete=true;return;}requestAnimationFrame(sample);
    }
    requestAnimationFrame(sample);
  `});
  await call('Page.reload',{ignoreCache:true});
  let result;
  for(let n=0;n<200;n++){
    await new Promise(r=>setTimeout(r,100));
    try{result=await evaluate(`globalThis.bootComplete?{frames:bootFrames,bootRemoved:!document.getElementById('boot'),title:document.title}:null`);}catch{}
    if(result)break;
  }
  if(!result)throw new Error('Startup did not complete');
  const early=result.frames.filter(f=>!f.ready&&f.canvas);
  if(!early.length)throw new Error('No intermediate canvas frames observed');
  if(early.some(f=>f.opacity!=='0'))throw new Error('Intermediate canvas was visible');
  const final=result.frames.at(-1);
  if(final.opacity!=='1'||!result.bootRemoved||!final.view)throw new Error('Editor was not revealed');
  if(final.view.offset[0]>=0)throw new Error('Editor revealed before home positioning');
  console.log(JSON.stringify({pass:true,hiddenIntermediateFrames:early.length,firstVisibleView:final.view,title:result.title}));
} finally {socket.close();}
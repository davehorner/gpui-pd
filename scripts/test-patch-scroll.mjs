import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
const profile=(await readFile('target/wasm-cold-browser-profile.txt','utf8')).trim();
const port=(await readFile(`${profile}/DevToolsActivePort`,'utf8')).split('\n')[0];
const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page=pages.find(p=>p.url.startsWith('http://127.0.0.1:57654/'));
assert(page,'Open the local test app first');
const socket=new WebSocket(page.webSocketDebuggerUrl);
await new Promise(r=>socket.onopen=r);
let id=0;const pending=new Map();
socket.onmessage=e=>{const m=JSON.parse(e.data);if(pending.has(m.id)){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(m.error):p.resolve(m.result);}};
const call=(method,params={})=>new Promise((resolve,reject)=>{pending.set(++id,{resolve,reject});socket.send(JSON.stringify({id,method,params}));});
async function evaluate(expression){const r=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true});if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value;}
try{
 await call('Page.reload',{ignoreCache:true});
 for(let i=0;i<120;i++){if(await evaluate(`!!globalThis.pd&&!document.getElementById('boot')`))break;await new Promise(r=>setTimeout(r,500));}
 const result=await evaluate(`(async()=>{
  pd.stop();
  const host=await import('./web/editor-host.js');
  const view=()=>JSON.parse(pd.command('canvas-view'));
  const pan=()=>pd.command('canvas-gesture',JSON.stringify({delta:[-100,-400],scale:1,anchor:[0,0]}));
  pd.load('#N canvas 0 0 2000 2000 12;\\n#X obj 1800 1800 osc~;\\n');pan();
  const before=view();
  const core=await fetch('./library/manifest.json').then(r=>r.json());
  await host.openEditorExample(core.examples[0].id);const example=view();
  pan();await host.openEditorExample('pd-help-osc~-help.pd');const help=view();
  pan();await host.openEditorExample(core.examples[1].id);const backToExample=view();
  pd.stop();return {before,example,help,backToExample};
 })()`);
 assert(result.before.offset[1]<0,'Test must start scrolled down');
 for(const key of ['example','help','backToExample'])assert.deepEqual(result[key].offset,[0,0],key);
 console.log('PASS: examples → help → examples reset canvas scroll',JSON.stringify(result));
 await evaluate(`pd.load('#N canvas 0 0 2000 3000 12;\\n#X obj 30 2500 noise~;\\n')`);
 await new Promise(r=>setTimeout(r,500));
 await evaluate(`pd.command('canvas-gesture',JSON.stringify({delta:[0,-600],scale:1,anchor:[0,0]}))`);
 await new Promise(r=>setTimeout(r,300));
 const down=await evaluate(`JSON.parse(pd.command('canvas-view'))`);
 await call('Input.dispatchMouseEvent',{type:'mouseWheel',x:down.origin[0]+100,y:down.origin[1]+100,deltaX:0,deltaY:-1200});
 await new Promise(r=>setTimeout(r,500));
 const up=await evaluate(`JSON.parse(pd.command('canvas-view'))`);
 assert(down.offset[1]<0);assert.equal(up.offset[1],0,'Real wheel must scroll back to top');
 await evaluate(`pd.stop();true`);
 console.log('PASS: actual wheel scrolls back to the document top');
}finally{socket.close();}

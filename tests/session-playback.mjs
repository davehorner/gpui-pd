import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

test('late Pd worklet consumes timed controls once, then holds on stop',()=>{
  let Processor;
  const env={AudioWorkletProcessor:class{},registerProcessor:(_,p)=>{Processor=p;},currentTime:0,sampleRate:48000};
  const source=fs.readFileSync(new URL('../web/pd-worklet.js',import.meta.url),'utf8');
  vm.runInNewContext(source.replace(/^import .*$/gm,''),env);
  const fired=[];
  const p=Object.assign(Object.create(Processor.prototype),{
    engine:{_gpui_pd_render:()=>0,HEAPF32:new Float32Array(128).fill(1)},
    api:{float:(r,v)=>fired.push([r,v]),bang:r=>fired.push([r])},
    port:{postMessage:()=>{}},meterFrames:0,meterFeedback:new Map(),
    outputSum:[0,0],outputPeak:[0,0],loaded:true,frame:64,sessionFrames:0
  });
  const packet={type:'session-playback',generation:1,ms:800,running:true,
    events:[{seq:1,ms:100,receiver:'slider',value:7},{seq:2,ms:500,receiver:'trigger',value:null}]};
  p.handle(packet);p.handle(packet);
  const tick=()=>{
    const output=new Float32Array(128);
    p.process([],[[output]]);
    env.currentTime+=128/48000;
    return output;
  };
  assert.ok(tick().every(x=>x===0));
  for(let i=0;i<110;i++)tick();
  assert.deepEqual(fired,[['slider',7],['trigger']]);
  assert.ok(tick().every(x=>x===1));
  // Restart a custom patch without a load message. Discard the old block and clock.
  const restart={...packet,generation:2,ms:0,events:[{seq:1,ms:0,receiver:'restart',value:null}]};
  p.handle(restart);
  assert.ok(tick().every(x=>x===1));
  assert.deepEqual(fired.at(-1),['restart']);
  p.handle({...restart,running:false});
  tick();
  assert.ok(tick().every(x=>x===0));
});


test('a newer bundled selection wins during a slow load without another checkpoint',async()=>{
  const source=fs.readFileSync(new URL('../web/editor-host.js',import.meta.url),'utf8');
  let release,started;
  const loading=new Promise(resolve=>{started=resolve;});
  const gate=new Promise(resolve=>{release=resolve;});
  const opened=[],sent=[];
  const examples=['shepard','fuego-salsa'].map(id=>({id,path:id+'.pd'}));
  const env={
    performance:{now:()=>100},engineLoaded:false,currentExample:null,
    musicLibrary:async()=>({manifest:{examples},files:examples.map(e=>({path:'/pd/'+e.path}))}),
    openExample:async id=>{
      opened.push(id);
      if(id==='shepard'){started();await gate;}
      env.engineLoaded=true;
      env.currentExample={id};
    },
    node:{port:{postMessage:m=>sent.push(m)}}
  };
  vm.runInNewContext(source.slice(source.indexOf('let sessionLayout,'),source.indexOf('async function loadPatch('))+';sessionLayout=[1,[]];',env);
  const send=(example,generation,ms)=>env.followPlayback({age:10,frame:{
    example,generation,ms,layout:1,running:true,baseline:[],events:[]
  }});
  const first=send('shepard',1,0);
  await loading;
  await send('fuego-salsa',2,100);
  await send('fuego-salsa',2,180);
  release();
  await first;
  assert.deepEqual(opened,['shepard','fuego-salsa']);
  assert.deepEqual(sent.map(m=>[m.generation,m.ms]),[[2,190]]);
  env.currentExample=null;
  await send('shepard',3,0);
  assert.equal(opened.length,2,'preserve a local custom document');
});

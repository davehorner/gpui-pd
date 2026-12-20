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

test('live graph acknowledgement gates controls and ignores obsolete loads',async()=>{
  const source=fs.readFileSync(new URL('../web/editor-host.js',import.meta.url),'utf8');
  const sent=[];
  const env={sessionDisposed:false,engineLoaded:true,suppressSync:false,revision:0,
    queueMicrotask,busy:false,post:m=>sent.push(m),wasm:{editor_command:()=>JSON.stringify(doc),playbackLayout:d=>[d.nodes.length,[]]},
    resumeAudio:()=>{},performance:{now:()=>100},node:{port:{postMessage:m=>sent.push(m)}}};
  const playback=source.slice(source.indexOf('let sessionLayout,'),source.indexOf('async function loadPatch('));
  const sync=source.slice(source.indexOf("if(command==='sync'){"),source.indexOf("if(command==='stop'){"));
  const session=source.slice(source.indexOf("if(command==='session-document'){"),source.indexOf("if(command==='session-detach'){"));
  vm.runInNewContext(playback+'; let dspRequested=false,currentExample=null;function dispatch(command,argument){'+session+sync+'}',env);
  const doc={nodes:[{kind:'obj',text:'osc~ 330'}]};
  env.dispatch('session-document','');
  await Promise.resolve();
  doc.nodes.push({kind:'obj',text:'dac~'});
  env.dispatch('session-document','');
  await Promise.resolve();
  assert.deepEqual(sent.map(m=>m.type),['session-load','session-load']);
  await env.followPlayback({age:0,frame:{generation:12,example:null,layout:2,ms:10,running:true,events:[],baseline:[]}});
  env.confirmSessionGraph(sent[0]);
  assert.equal(sent.length,2);
  env.confirmSessionGraph(sent[1]);
  assert.equal(sent.at(-1).generation,12);
  env.dispatch('session-document','');
  await Promise.resolve();
  assert.equal(sent.length,3);
});

test('disconnect preserves a viewer session tab until a local edit',async()=>{
  const source=fs.readFileSync(new URL('../web/editor-host.js',import.meta.url),'utf8');
  const opened=[];
  const env={performance:{now:()=>0},node:{port:{postMessage(){}}},engineLoaded:true,currentExample:null,
    musicLibrary:async()=>({manifest:{examples:[{id:'brisa-bachata',path:'music/brisa-bachata.pd'}]},
      files:[{path:'/pd/music/brisa-bachata.pd'}]}),
    openExample:async id=>{opened.push(id);env.currentExample={id};}};
  const playback=source.slice(source.indexOf('let sessionLayout,'),source.indexOf('async function loadPatch('));
  const detach=source.slice(source.indexOf("if(command==='session-local'){"),source.indexOf("if(command==='session-playback'){"));
  vm.runInNewContext(playback+';sessionDocument=true;function dispatch(command){'+detach+'}',env);
  const join=()=>env.followPlayback({age:0,frame:{generation:3,example:'brisa-bachata',running:true,layout:1,baseline:[],events:[]}});
  env.dispatch('session-detach');
  await join();
  assert.deepEqual(opened,['brisa-bachata']);
  env.currentExample=null;
  env.dispatch('session-local');
  env.dispatch('session-detach');
  await join();
  assert.equal(opened.length,1);
});

test('queued slider positions are replaced without dropping discrete controls',()=>{
  let Processor;
  const env={AudioWorkletProcessor:class{},registerProcessor:(_,p)=>{Processor=p;},currentTime:0,sampleRate:48000};
  const source=fs.readFileSync(new URL('../web/pd-worklet.js',import.meta.url),'utf8');
  vm.runInNewContext(source.replace(/^import .*$/gm,''),env);
  const p=Object.assign(Object.create(Processor.prototype),{loaded:true,meterFeedback:new Map()});
  p.setMeters({nodes:[
    {id:4,kind:'obj',text:'hsl 100 20 0 880'},
    {id:6,kind:'obj',text:'hradio 20 1 0 5'},
    {id:7,kind:'obj',text:'nbx 5 22 0 1000'},
    {id:8,kind:'floatatom',text:'5 0 0 0'},
    {id:9,kind:'obj',text:'else/knob 50 0 1'}
  ]});
  const send=(seq,receiver,value)=>p.handle({type:'session-playback',generation:1,ms:seq,running:true,
    events:[{seq,ms:seq+80,receiver,value}]});
  for(let i=1;i<=400;i++)send(i,'__gpui_in_4',i);
  assert.equal(p.follow.pending.length,1);
  assert.equal(p.follow.pending[0].ms,81);
  send(401,'bang',null);
  send(402,'__gpui_in_4',440);
  send(403,'gate',0);
  send(404,'gate',1);
  send(405,'__gpui_in_4',660);
  send(10,'__gpui_in_4',10);
  assert.equal(p.follow.ms,405);
  assert.deepEqual(Array.from(p.follow.pending,e=>e.value),[400,null,440,0,1,660]);
  for (const id of [6,7,8,9]) {
    send(500+id*2,'__gpui_in_'+id,0);
    send(501+id*2,'__gpui_in_'+id,1);
  }
  assert.deepEqual(Array.from(p.follow.pending.slice(6),e=>e.value),[0,1,1,1,1]);
});

import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import createEngine from '../crates/pd-runtime/web/engine/pd-engine.js';
import {PdMidiScheduler} from '../crates/pd-runtime/web/midi-worklet.js';
const root=new URL('../crates/pd-runtime/',import.meta.url);
const module=await WebAssembly.compile(await readFile(new URL('web/engine/pd-engine.wasm',root)));
const errors=[];
const engine=await createEngine({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},onPdPrint:text=>{if(/error:|couldn't create/i.test(text))errors.push(text);}});
assert.equal(engine._gpui_pd_init(48000),0);engine.FS.mkdir('/emidi');
for(const name of ['midi.pd','emidi-voice.pd'])engine.FS.writeFile('/emidi/'+(name==='midi.pd'?'main.pd':name),await readFile(new URL('patches/'+name,root),'utf8'));
assert.equal(engine.cwrap('gpui_pd_open_at','number',['string'])('/emidi'),64);
const start=engine.cwrap('libpd_start_message','number',['number']),add=engine.cwrap('libpd_add_float',null,['number']),finish=engine.cwrap('libpd_finish_list','number',['string']);
const float=engine.cwrap('libpd_float','number',['string','number']),bang=engine.cwrap('libpd_bang','number',['string']);
let delivered=0;
const scheduler=new PdMidiScheduler({note(n){delivered++;start(5);for(const v of [n.key,n.velocity,n.length*1000,n.program,n.channel])add(v);finish('emidi-note');},clear(){bang('emidi-clear');},transpose(value){float('emidi-transpose',value);}});
scheduler.message({type:'note',at:.1,length:.3,key:69,velocity:110,channel:0,program:0});
let energy=0,early=0;
for(let block=0;block<600;block++){
  scheduler.dispatch(block*64/48000);const pointer=engine._gpui_pd_render()>>2;
  for(let i=0;i<128;i++){const v=engine.HEAPF32[pointer+i];assert.ok(Number.isFinite(v));if(block<75)early+=v*v;energy+=v*v;}
}
assert.equal(early,0,'Scheduled notes must not start before the audio deadline');assert.equal(delivered,1);assert.ok(energy>1,'Actual Pd must render MIDI notes');
scheduler.message({type:'note',at:100,length:1,key:60,velocity:100,channel:0,program:0});scheduler.message({type:'clear'});assert.equal(scheduler.events.length,0);
for(let block=0;block<200;block++)engine._gpui_pd_render();const pointer=engine._gpui_pd_render()>>2;
assert.ok(engine.HEAPF32.slice(pointer,pointer+128).every(v=>Math.abs(v)<.0001),'Clear must silence the native Pd voices');
for(const data of [{at:NaN,key:60},{at:0,key:200}])scheduler.message({type:'note',length:1,velocity:100,channel:0,program:0,...data});assert.equal(scheduler.events.length,0);
for(let i=0;i<5000;i++)scheduler.message({type:'note',at:100+i,length:1,key:60,velocity:100,channel:0,program:0});assert.equal(scheduler.events.length,4096,'The lookahead queue must remain bounded');
assert.deepEqual(errors,[]);
console.log('PASS: reusable Pd worklet scheduling, real MIDI-patch audio, silence before deadlines, cancellation, release tails, invalid input and bounded queue');

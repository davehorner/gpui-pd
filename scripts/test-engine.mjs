// Uses the SDK's Node executable for a build-time smoke test. No npm packages.
import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
import createEngine from '../web/engine/pd-engine.js';
const binary=await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url));
const module=await WebAssembly.compile(binary);
const feedback=[];
const engine=await createEngine({instantiateWasm(imports,ready){const instance=new WebAssembly.Instance(module,imports);ready(instance,module);return instance.exports;},onPdPrint:()=>{},onPdFloat:(name,value)=>feedback.push([name,value])});
const wrap=(name,result,args)=>engine.cwrap(name,result,args);
assert.equal(wrap('gpui_pd_init','number',['number'])(48000),0);
engine.FS.mkdir('/patches');
engine.FS.writeFile('/patches/main.pd',`#N canvas 0 0 800 600 12;
#X obj 20 20 r frequency;
#N canvas 0 0 400 300 voice 0;
#X obj 20 20 inlet;
#X obj 20 80 osc~ 220;
#X obj 20 140 outlet~;
#X connect 0 0 1 0;
#X connect 1 0 2 0;
#X restore 20 90 pd voice;
#X obj 20 150 *~ 0.05;
#X obj 20 200 dac~;
#X obj 200 20 s feedback;
#N canvas 0 0 400 300 graph 0;
#X array smoke 4 float 3;
#A 0 0.25 -0.25 0.75 -0.75;
#X coords 0 1 3 -1 200 100 1;
#X restore 300 100 graph;
#X connect 0 0 1 0;
#X connect 0 0 4 0;
#X connect 1 0 2 0;
#X connect 2 0 3 0;
#X connect 2 0 3 1;
`);
const bind=wrap('libpd_bind','number',['string'])('feedback');
assert.equal(wrap('gpui_pd_open','number',[])(),64);
wrap('libpd_float','number',['string','number'])('frequency',440);
assert.deepEqual(feedback.at(-1),['feedback',440]);
let peak=0;
for(let block=0;block<32;block++){
  const offset=engine._gpui_pd_render()>>2;
  for(let i=0;i<128;i++){const sample=engine.HEAPF32[offset+i];assert.ok(Number.isFinite(sample));peak=Math.max(peak,Math.abs(sample));}
}
assert.ok(peak>0.01&&peak<=0.051,`Unexpected oscillator peak ${peak}`);
const ptr=engine._malloc(16);
assert.equal(wrap('libpd_read_array','number',['number','string','number','number'])(ptr,'smoke',0,4),0);
assert.deepEqual([...engine.HEAPF32.subarray(ptr>>2,(ptr>>2)+4)],[0.25,-0.25,0.75,-0.75]);
engine.HEAPF32.set([0.5,0.6],ptr>>2);
assert.equal(wrap('libpd_write_array','number',['string','number','number','number'])('smoke',1,ptr,2),0);
assert.equal(wrap('libpd_read_array','number',['number','string','number','number'])(ptr,'smoke',0,4),0);
assert.ok(Math.abs(engine.HEAPF32[(ptr>>2)+1]-0.5)<0.0001);
assert.ok(Math.abs(engine.HEAPF32[(ptr>>2)+2]-0.6)<0.0001);
engine._free(ptr);engine._libpd_unbind(bind);
console.log(`PASS: upstream Pd nested DSP, message feedback, array read/write; peak=${peak.toFixed(4)}`);
// #N struct uses a void message ABI even though its C implementation returns
// a pointer. A mismatched registration traps before the canvas is opened.
engine.FS.writeFile('/patches/main.pd',`#N struct wasm-template float x float y;
#N canvas 0 0 400 300 12;
#N canvas 0 0 200 200 wasm-template 0;
#X obj 10 10 struct wasm-template float x float y;
#X restore 10 10 pd wasm-template;
#X obj 10 60 element wasm-template items;
#X obj 10 100 readsf~;
#X obj 10 140 writesf~;
`);
assert.equal(engine._gpui_pd_open(),64);
engine.FS.writeFile('/patches/main.pd','#N canvas 0 0 400 300 12;\n');
assert.equal(engine._gpui_pd_open(),64);
console.log('PASS: serialized templates, element destructor and threadless streaming objects load and close without WASM traps');

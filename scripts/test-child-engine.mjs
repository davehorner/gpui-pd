// Isolated Pd child audio/messages through the optimized WASM engine. No npm.
import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
import createEngine from '../web/engine/pd-engine.js';
const binary=await readFile(new URL('../web/engine/pd-engine.wasm',import.meta.url));
const module=await WebAssembly.compile(binary);
const prints=[];
const engine=await createEngine({instantiateWasm(imports,ready){const instance=new WebAssembly.Instance(module,imports);ready(instance,module);return instance.exports;},onPdPrint:s=>prints.push(s)});
assert.equal(engine._gpui_pd_init(48000),0);
engine.FS.mkdir('/patches');
engine.FS.writeFile('/patches/child.pd','#N canvas 0 0 400 300 12;#X obj 20 20 adc~;#X obj 20 80 dac~;#X obj 200 20 r ping;#X obj 200 80 stdout;#X connect 0 0 1 0;#X connect 0 1 1 1;#X connect 2 0 3 0;');
engine.FS.writeFile('/patches/main.pd','#N canvas 0 0 500 400 12;#X obj 20 20 r control;#X obj 20 60 pd~;#X obj 20 100 print child;#X obj 20 140 dac~;#X obj 240 20 sig~ 0.25;#X obj 340 20 sig~ 0.5;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;#X connect 1 2 3 1;#X connect 4 0 1 0;#X connect 5 0 1 1;');
assert.equal(engine._gpui_pd_open(),64);
const begin=engine.cwrap('libpd_start_message','number',['number']);
const symbol=engine.cwrap('libpd_add_symbol',null,['string']);
const finish=engine.cwrap('libpd_finish_message','number',['string','string']);
function message(selector,...args){begin(args.length);for(const arg of args)symbol(arg);assert.equal(finish('control',selector),0);}
function block(){const ptr=engine._gpui_pd_render()>>2;return engine.HEAPF32.slice(ptr,ptr+128);}
for(let iteration=0;iteration<3;iteration++){
  message('pd~','start','-nogui','child.pd');block();
  const samples=block();for(let i=0;i<128;i++)assert.ok(Math.abs(samples[i]-(i%2?0.5:0.25))<1e-6,`sample ${i}: ${samples[i]}`);
  message('ping','hello');assert.ok(prints.join('').includes('child: hello'));
  message('pd~','stop');block();assert.ok(block().every(v=>v===0));
}
assert.ok(!prints.join('').includes('error:'),prints.join(''));
console.log('WASM pd~: stereo audio, messages, stdout, and repeated start/stop passed.');
